//! 基因工业玩法验收：读分片，驱动 `bio_gene_industry` 公开接口。
//! 期望值（功率、上限、时长、份数）按登记册说明列手工推导，不取自被测实现。

use mw_genome::bio_gene_industry::*;
use mw_genome::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

struct Site(u8);

impl SiteView for Site {
    fn climate(&self) -> Climate {
        Climate {
            temp: 2,
            humid: self.0,
        }
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-gene-industry/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn field(id: &str, key: &str) -> Value {
    let s = shard();
    let e = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    e.unwrap()["fields"][key].clone()
}

fn schema() -> Schema {
    Schema::from_json(include_str!("fixtures/bee_schema.json")).unwrap()
}

fn mods(y: u8, l: u8, t: u8, h: u8, lp: u8) -> ApiaryModules {
    ApiaryModules {
        yield_boost: y,
        life: l,
        temp: t,
        humid: h,
        loop_: lp,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-gene-industry"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 13);
}

#[test]
fn apiary_power_adds_base_and_module_draws() {
    assert_eq!(APIARY_SLOTS, 4);
    assert_eq!(field("base:apiary_industrial_t3", "module_slots"), 4);
    assert_eq!(mods(0, 0, 0, 0, 0).power_per_s(), 8);
    // 8 + 3*8 + 4
    assert_eq!(mods(3, 1, 0, 0, 0).power_per_s(), 36);
    // 8 + 4 + 6 + 6 + 2
    assert_eq!(mods(0, 1, 1, 1, 1).power_per_s(), 26);
    assert_eq!(energy(8, 60_000), 480);
    assert_eq!(field("base:apiary_module_yield", "power_per_s"), 8);
    assert_eq!(field("base:apiary_module_life", "power_per_s"), 4);
    assert_eq!(field("base:apiary_module_temp", "power_per_s"), 6);
    assert_eq!(field("base:apiary_module_humid", "power_per_s"), 6);
    assert_eq!(field("base:apiary_module_loop", "power_per_s"), 2);
}

#[test]
fn module_caps_and_slots_are_enforced() {
    assert_eq!(mods(3, 1, 0, 0, 0).validate(), Ok(()));
    assert_eq!(
        mods(2, 1, 1, 1, 1).validate(),
        Err(ModuleError::OverSlots { have: 6 })
    );
    assert_eq!(
        mods(4, 0, 0, 0, 0).validate(),
        Err(ModuleError::OverCap(Module::Yield))
    );
    assert_eq!(
        mods(0, 2, 0, 0, 0).validate(),
        Err(ModuleError::OverCap(Module::Life))
    );
    assert_eq!(
        mods(0, 0, 2, 1, 0).validate(),
        Err(ModuleError::OverClimate { have: 3 })
    );
    assert_eq!(mods(0, 0, 1, 1, 1).validate(), Ok(()));
    assert_eq!(field("base:apiary_module_yield", "cap"), 3);
    assert_eq!(field("base:apiary_module_temp", "group_cap"), 2);
}

#[test]
fn module_effects_follow_listed_numbers() {
    assert_eq!(mods(3, 0, 0, 0, 0).yield_bonus(), 120);
    assert_eq!(field("base:apiary_module_yield", "yield_bonus"), 40);
    assert_eq!(mods(0, 0, 0, 0, 0).lifespan_ms(600_000), 600_000);
    assert_eq!(mods(0, 1, 0, 0, 0).lifespan_ms(600_000), 1_200_000);
    let c = Climate { temp: 2, humid: 1 };
    let m = mods(0, 0, 1, 1, 0);
    assert_eq!(m.shifted_climate(c, 1, -1), Climate { temp: 3, humid: 0 });
    assert_eq!(m.shifted_climate(c, -1, 1), Climate { temp: 1, humid: 2 });
    assert_eq!(mods(0, 0, 0, 0, 0).shifted_climate(c, 1, 1), c);
    assert_eq!(mods(0, 0, 0, 0, 1).loop_leftover(), Some((1, 1)));
    assert_eq!(mods(0, 0, 0, 0, 0).loop_leftover(), None);
}

fn bees() -> (Genome, Genome) {
    let mother = Genome {
        genes: vec![Gene::pure(0); 3],
        identified: 7,
    };
    let mut father = mother.clone();
    father.genes[0] = Gene::pure(1);
    (mother, father)
}

#[test]
fn chamber_mutates_for_certain_after_120_seconds() {
    let s = schema();
    let t = MutationTable::from_json(&s, include_str!("fixtures/bee_mutations.json")).unwrap();
    let (m, f) = bees();
    assert_eq!(chamber_start(0, 0), Err(JobError::Short));
    let job = chamber_start(1, 5_000).unwrap();
    let mut child = m.clone();
    let early = chamber_finish(job, 124_999, &s, &t, (&m, &f), &Site(1), &mut child);
    assert_eq!(early, Err(JobError::NotReady { left_ms: 1 }));
    let blocked = chamber_finish(job, 125_000, &s, &t, (&m, &f), &Site(0), &mut child);
    assert_eq!(
        blocked,
        Err(JobError::Blocked(vec![(
            0,
            vec![Missing::Humid { need: 1, have: 0 }]
        )]))
    );
    assert_eq!(child, m);
    let ok = chamber_finish(job, 125_000, &s, &t, (&m, &f), &Site(1), &mut child);
    assert_eq!(ok, Ok(0));
    assert_eq!(child.genes[0], Gene::pure(2));
    assert_eq!(energy(CHAMBER_POWER, CHAMBER_MS), 7_680);
    assert_eq!(field("base:mutagen_chamber_t4", "power_per_s"), 64);
    assert_eq!(
        field("base:mutagen_chamber_t4", "recipes")[0]["ms"],
        120_000
    );
}

#[test]
fn template_writer_only_takes_registered_alleles_on_empty_cards() {
    let s = schema();
    let mut bank = GeneBank::new();
    for (locus, a) in [(0, 1), (1, 2), (2, 0)] {
        assert!(bank.register(&s, locus, a));
    }
    let picks = [Some(1), Some(2), Some(0)];
    let mut card = DataCard::default();
    assert_eq!(write_template(&s, &bank, &picks, &mut card), Ok(()));
    assert_eq!(card.template.as_ref().unwrap().picks, [1, 2, 0]);
    let again = write_template(&s, &bank, &picks, &mut card);
    assert_eq!(again, Err(WriteError::CardNotEmpty));
    let mut blank = DataCard::default();
    let gaps = write_template(&s, &bank, &[Some(1), Some(0), None], &mut blank);
    assert_eq!(
        gaps,
        Err(WriteError::Gaps(vec![
            Gap::NotRegistered("work".into()),
            Gap::NotPicked("temp_tol".into())
        ]))
    );
    assert_eq!(blank, DataCard::default());
}

#[test]
fn vat_makes_a_pure_individual_and_keeps_the_template() {
    let s = schema();
    let mut bank = GeneBank::new();
    for (locus, a) in [(0, 2), (1, 1), (2, 2)] {
        bank.register(&s, locus, a);
    }
    let mut card = DataCard::default();
    write_template(&s, &bank, &[Some(2), Some(1), Some(2)], &mut card).unwrap();
    let tpl = card.template.clone().unwrap();
    assert_eq!(vat_start(2, 8, 0), Err(JobError::Short));
    assert_eq!(vat_start(3, 0, 0), Err(JobError::NoOutputSpace));
    let job = vat_start(3, 1, 10_000).unwrap();
    assert_eq!(
        vat_finish(job, 209_999, &s, &tpl),
        Err(JobError::NotReady { left_ms: 1 })
    );
    let (g, quarters) = vat_finish(job, 210_000, &s, &tpl).unwrap();
    assert_eq!(quarters, 1);
    assert!(g.genes.iter().all(Gene::is_pure));
    let alleles: Vec<AlleleIx> = g.genes.iter().map(|x| x.first).collect();
    assert_eq!(alleles, [2, 1, 2]);
    assert_eq!(g.identified, 7);
    assert_eq!(card.template, Some(tpl));
    assert_eq!(energy(VAT_POWER, VAT_MS), 40_000);
    assert_eq!(field("base:growth_vat_t5", "medium_count"), 3);
    assert_eq!(field("base:growth_vat_t5", "recipes")[0]["ms"], 200_000);
    assert_eq!(field("base:growth_vat_t5", "byproduct")["quarters"], 1);
    assert_eq!(field("base:fluid_spent_medium", "quarters_per_run"), 1);
}
