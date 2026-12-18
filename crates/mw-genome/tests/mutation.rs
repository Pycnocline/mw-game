use mw_genome::*;
use serde_json::json;

#[derive(Default)]
struct Site {
    humid: u8,
    ore: bool,
    water: u32,
}

impl SiteView for Site {
    fn climate(&self) -> Climate {
        Climate {
            temp: 2,
            humid: self.humid,
        }
    }
    fn block_within(&self, block: &str, radius: u8) -> bool {
        self.ore && block == "ore_root_iron" && radius == 4
    }
    fn fluid_micro(&self, fluid: &str) -> u32 {
        assert_eq!(fluid, "water");
        self.water
    }
    fn region(&self) -> &str {
        "plain"
    }
}

fn fixtures() -> (Schema, MutationTable) {
    let s = Schema::from_json(include_str!("fixtures/bee_schema.json")).unwrap();
    let table = MutationTable::from_json(&s, include_str!("fixtures/bee_mutations.json")).unwrap();
    (s, table)
}

fn bees() -> (Genome, Genome) {
    let mother = Genome {
        genes: vec![Gene::pure(0); 3],
        identified: 7,
    };
    let mut father = mother.clone();
    father.genes[0] = Gene {
        first: 2,
        second: 1,
    };
    (mother, father)
}

#[test]
fn eligibility_uses_expressed_parents_and_only_replaces_first() {
    let (s, t) = fixtures();
    let (m, mut f) = bees();
    f.genes[0] = Gene::pure(1);
    let mut child = inherit(&s, &m, &f, &mut SeqRoller::new(&[0; 6]));
    let original = child.clone();
    let mut site = Site::default();
    let mut r = SeqRoller::new(&[1500, 1499]);
    let report = mutate_child(&s, &t, &m, &f, &site, &mut r, &mut child);
    let blocked = vec![(0, vec![Missing::Humid { need: 1, have: 0 }])];
    assert_eq!(report.blocked, blocked);
    assert_eq!(report.rolled, []);
    assert_eq!(r.left(), 2);
    assert_eq!(
        force_mutate(&s, &t, &m, &f, &site, &mut child),
        Err(blocked)
    );
    site.humid = 1;
    assert_eq!(
        mutate_child(&s, &t, &m, &f, &site, &mut r, &mut child).hit,
        None
    );
    assert_eq!(child, original);
    assert_eq!(
        mutate_child(&s, &t, &m, &f, &site, &mut r, &mut child).hit,
        Some(0)
    );
    assert_eq!(
        child.genes[0],
        Gene {
            first: 2,
            second: 1
        }
    );
    assert_eq!(child.expressed(&s, 0), 1);
    assert_eq!(child.genes[1..], original.genes[1..]);
    assert_eq!(force_mutate(&s, &t, &f, &m, &site, &mut child), Ok(0));
    assert_eq!(child.genes[0], Gene::pure(2));
    assert_eq!(child.genes[1..], original.genes[1..]);
}

#[test]
fn stable_row_numbers_skip_ineligible_rows_and_stop_on_first_success() {
    let (mut s, mut t) = fixtures();
    s.loci[0].alleles.push(AlleleDef {
        id: "ore_iron".into(),
        dominant: true,
    });
    t.rules.push(MutationRule {
        parents: (1, 0),
        result: 3,
        chance: 800,
        conds: vec![Cond::NearBlock {
            block: "ore_root_iron".into(),
            radius: 4,
        }],
    });
    let mut site = Site {
        humid: 1,
        ..Site::default()
    };
    let mut r = SeqRoller::new(&[1600]);
    let report = mutate_rows(&t, (1, 0), &site, &mut r);
    assert_eq!(report.hit, None);
    assert_eq!(report.rolled, [(0, 1600)]);
    assert_eq!(
        report.blocked,
        [(1, vec![Missing::Block("ore_root_iron".into())])]
    );
    site.ore = true;
    let mut r = SeqRoller::new(&[1600, 700, 700, 0, 0]);
    assert_eq!(mutate_rows(&t, (0, 1), &site, &mut r).hit, Some(1));
    site.humid = 0;
    let report = mutate_rows(&t, (1, 0), &site, &mut r);
    assert_eq!(report.hit, Some(1));
    assert_eq!(report.rolled, [(1, 700)]);
    site.humid = 1;
    assert_eq!(mutate_rows(&t, (0, 1), &site, &mut r).hit, Some(0));
    assert_eq!(
        mutate_rows(&t, (1, 2), &site, &mut r),
        MutateReport::default()
    );
    assert_eq!(r.left(), 1);

    let (m, f) = bees();
    let mut child = m.clone();
    site.humid = 0;
    assert_eq!(force_mutate(&s, &t, &m, &f, &site, &mut child), Ok(1));
    assert_eq!(child.genes[0], Gene::pure(3));
}

#[test]
fn blocked_rows_report_all_requirements_and_only_hits_cost_fluid() {
    let (_, mut t) = fixtures();
    t.rules[0].conds = vec![
        Cond::TempAtMost(1),
        Cond::HumidAtMost(0),
        Cond::Region("marsh".into()),
        Cond::Fluid {
            name: "water".into(),
            micro: 1000,
        },
    ];
    let mut site = Site {
        humid: 1,
        water: 999,
        ..Site::default()
    };
    let mut r = SeqRoller::new(&[1500, 1499]);
    let report = mutate_rows(&t, (0, 1), &site, &mut r);
    assert_eq!(
        report.blocked,
        [(
            0,
            vec![
                Missing::Temp { need: 1, have: 2 },
                Missing::Humid { need: 0, have: 1 },
                Missing::Region("marsh".into()),
                Missing::Fluid {
                    name: "water".into(),
                    need: 1000,
                    have: 999
                },
            ]
        )]
    );
    assert_eq!(report.fluid, None);
    assert_eq!(report.rolled, []);
    site.water = 1000;
    t.rules[0].conds[0] = Cond::TempAtLeast(2);
    t.rules[0].conds[1] = Cond::HumidAtMost(1);
    t.rules[0].conds[2] = Cond::Region("plain".into());
    assert_eq!(mutate_rows(&t, (0, 1), &site, &mut r).fluid, None);
    assert_eq!(
        mutate_rows(&t, (0, 1), &site, &mut r).fluid,
        Some(("water".into(), 1000))
    );
    assert_eq!(site.water, 1000);
}

#[test]
fn mutation_input_checks_range_and_names() {
    let (s, _) = fixtures();
    let mut row = json!({"parents":["shade","wild"],"result":"nectar","chance":10000});
    let parse = |row: &serde_json::Value| {
        MutationTable::from_json(&s, &json!({"locus":"species","rules":[row]}).to_string())
    };
    assert_eq!(parse(&row).unwrap().rules[0].parents, (1, 0));
    row["chance"] = json!(10001);
    assert!(parse(&row).is_err());
    row["chance"] = json!(0);
    for c in [
        json!({"humid_at_least":3}),
        json!({"temp_at_most":5}),
        json!({"near_block":{"block":"root","radius":0}}),
        json!({"fluid":{"name":"water","micro":0}}),
        json!({"region":""}),
    ] {
        row["conds"] = json!([c]);
        assert!(parse(&row).is_err());
    }
    row["conds"] = json!([]);
    row["result"] = json!("ghost");
    assert!(parse(&row).unwrap_err().contains("ghost"));
    assert!(MutationTable::from_json(&s, r#"{"locus":"absent","rules":[]}"#).is_err());
}
