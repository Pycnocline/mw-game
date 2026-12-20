//! 发酵缸、培养箱与培养罐玩法验收：读分片，驱动 `bio_culture_vat` 与 `Vat`。
//! 期望值取自登记册说明列与设计文档验收样例，手工推导。

use mw_culture::bio_culture_vat::*;
use mw_culture::{Vat, VatIo, VatRules, VatStall};
use mw_genome::{Capacity, Space};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const ETHANOL: &str = "base:fluid_ethanol";
const YEAST: &str = "base:strain_yeast";
const LEACH: &str = "base:strain_leach";

fn entries() -> Vec<Value> {
    let p = format!("{ROOT}/shards/bio-culture-vat/shard.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    v["entries"].as_array().unwrap().clone()
}

fn entry(id: &str) -> Value {
    entries().into_iter().find(|e| e["id"] == id).unwrap()
}

fn rules() -> VatRules {
    vat_rules_from_entries(&entries()).unwrap()
}

struct Io {
    temp: u8,
    power: u32,
    space: Capacity,
    stock: BTreeMap<String, u32>,
}
impl Io {
    fn new(temp: u8) -> Self {
        let stock = ["fruit_puree", "water", "tailings", "fluid_honey", "biomass"]
            .iter()
            .map(|k| (format!("base:{k}"), 100))
            .collect();
        Self {
            temp,
            power: 128,
            space: Capacity(100),
            stock,
        }
    }
    fn have_item(&self, k: &str) -> u32 {
        self.stock[k]
    }
}
impl VatIo for Io {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn region_temp(&self) -> u8 {
        self.temp
    }
    fn nutrient_supplied(&self) -> bool {
        true
    }
    fn space(&self) -> &dyn Space {
        &self.space
    }
    fn have(&self, k: &str) -> u32 {
        self.stock[k]
    }
    fn take(&mut self, k: &str, n: u32) -> bool {
        let have = self.stock.get_mut(k).unwrap();
        if *have < n {
            return false;
        }
        *have -= n;
        true
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-culture-vat"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = entries()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 17);
}

#[test]
fn rules_load_from_shard_with_register_values() {
    let r = rules();
    assert_eq!((r.base_power_w, r.hand_time_x), (16, 4));
    // 酵母、浸出菌最适暖（3）；酶菌、培养菌最适温（2）。
    let t: Vec<_> = r
        .strains
        .iter()
        .map(|s| (s.id.as_str(), s.optimal_temp))
        .collect();
    assert_eq!(
        t,
        [
            (YEAST, 3),
            ("base:strain_enzyme", 2),
            ("base:strain_culture", 2),
            (LEACH, 3)
        ]
    );
    assert_eq!(entry("base:strain_yeast")["fields"]["consumed"], false);
    assert_eq!(entry("base:culture_vat_t3")["fields"]["strain_slots"], 1);
    let res = entry("base:leach_residue");
    assert_eq!(
        (
            &res["fields"]["accompany_micro"],
            &res["fields"]["trace_micro"]
        ),
        (&60.into(), &60.into())
    );
    assert_eq!(residue_micro(2), (120, 120));
    assert!(is_strain(YEAST) && !is_strain("base:biomass"));
}

#[test]
fn hand_vat_uses_region_band_and_four_times_duration() {
    // 温带（2）下酵母（最适 3）差一档，吻合度 75%；手工缸每次 480,000 毫秒，2 份乙醇折合 2,000 千分件。
    let r = rules();
    let mut v = Vat::new(true);
    v.inoculate(YEAST, 0).unwrap();
    let mut io = Io::new(2);
    io.power = 0;
    assert_eq!(v.power_need(&r, &io), 0);
    // 第一次 2,000×75% = 1,500，出 1 份余 500；第二次累计 2,000，再出 2 份。
    assert_eq!(v.advance_to(479_999, &r, &mut io).produced, []);
    assert_eq!(
        v.advance_to(480_000, &r, &mut io).produced,
        [(ETHANOL.into(), 1)]
    );
    assert_eq!(v.remainder(YEAST, ETHANOL), 50_000);
    assert_eq!(
        v.advance_to(960_000, &r, &mut io).produced,
        [(ETHANOL.into(), 2)]
    );
    assert_eq!(v.remainder(YEAST, ETHANOL), 0);
}

#[test]
fn vat_colony_groups_locked_and_target_band_power() {
    let r = rules();
    let mut v = Vat::new(false);
    v.inoculate(YEAST, 0).unwrap();
    let mut io = Io::new(2);
    v.advance_to(60_000, &r, &mut io);
    assert_eq!((v.colony(), io.have_item("base:fruit_puree")), (40, 96));
    v.advance_to(120_000, &r, &mut io);
    assert_eq!(v.colony(), 160);
    // 第 180 秒首批一组完工：2,000×75% = 1,500，得 1 份余 500；新批锁定四组，扣果泥水各 16。
    assert_eq!(
        v.advance_to(180_000, &r, &mut io).produced,
        [(ETHANOL.into(), 1)]
    );
    assert_eq!(v.remainder(YEAST, ETHANOL), 50_000);
    assert_eq!(
        (io.have_item("base:fruit_puree"), io.have_item("base:water")),
        (80, 80)
    );
    // 第 300 秒四组完工：8,000×75% = 6,000，加余数共 6.5，得 6 份余 500，累计 7 份。
    assert_eq!(
        v.advance_to(300_000, &r, &mut io).produced,
        [(ETHANOL.into(), 6)]
    );
    assert_eq!(v.remainder(YEAST, ETHANOL), 50_000);
    // 目标温度设为暖：在制批次的功率已锁定为 16，下一批起 16 + 8 = 24，吻合度回到 100%。
    v.set_target_temp(Some(3));
    assert_eq!(v.power_need(&r, &io), BASE_POWER_W);
    v.advance_to(420_000, &r, &mut io);
    assert_eq!(v.power_need(&r, &io), BASE_POWER_W + SHIFT_POWER_W);
}

fn run_leach(temp: u8, until: u64, cap: u32) -> (Vec<(String, u32)>, u32) {
    let mut r = rules();
    r.colony_cap = COLONY_CAP.min(cap);
    let mut io = Io::new(temp);
    let mut v = Vat::new(false);
    v.inoculate(LEACH, 0).unwrap();
    let got = v.advance_to(until, &r, &mut io);
    (got.produced, v.remainder(LEACH, "base:leach_residue"))
}

#[test]
fn leach_conserves_mass_in_micro_parts() {
    // 尾砂 120 微份（主金属 60、伴生 30、痕量 30）；碎粉 30 微份；浸出渣 1 份 120 微份。
    let n = |p: &[(String, u32)], k: &str| p.iter().find(|x| x.0 == k).map_or(0, |x| x.1);
    // 温度完全吻合：4 份尾砂 480 微份 → 8 碎粉（240）+ 2 份浸出渣（240）。
    let (p, rem) = run_leach(3, 360_000, 40);
    assert_eq!(
        (
            n(&p, "base:fines_main"),
            n(&p, "base:leach_residue"),
            n(&p, "base:tailings"),
            rem
        ),
        (8, 2, 0, 0)
    );
    // 吻合度 75%：退回 1 份尾砂；6 碎粉（180）+ 1 份浸出渣（120）+ 退回 120 + 余数半份 60 = 480。
    let (p, rem) = run_leach(2, 360_000, 40);
    assert_eq!(
        (
            n(&p, "base:fines_main"),
            n(&p, "base:leach_residue"),
            n(&p, "base:tailings"),
            rem
        ),
        (6, 1, 1, 50_000)
    );
    let total = 30 * 6 + 120 * (1 + 1) + 120 * u64::from(rem) / 100_000;
    assert_eq!(total, 480);
    // 第二批同样一组：累计器余数 0.5 + 1.5 = 2，交付 2 份浸出渣，余数归零。
    let (p, rem) = run_leach(2, 660_000, 40);
    assert_eq!((n(&p, "base:leach_residue"), rem), (3, 0));
}

#[test]
fn cold_vat_and_full_storage_do_not_start() {
    let r = rules();
    let mut v = Vat::new(false);
    v.inoculate(LEACH, 0).unwrap();
    // 寒带（0）与浸出菌最适暖（3）差三档，不开工，不扣尾砂和水。
    let mut io = Io::new(0);
    let got = v.advance_to(60_000, &r, &mut io);
    assert_eq!(
        (got.stall, got.power_ms),
        (Some(VatStall::Temp { below: 3 }), 0)
    );
    assert_eq!(
        (io.have_item("base:tailings"), io.have_item("base:water")),
        (100, 100)
    );
    // 一组产出 8 碎粉 + 2 浸出渣共 10 件；仓位只有 9 时缺 1，不扣料；10 时开工。
    io.temp = 3;
    io.space = Capacity(9);
    assert_eq!(
        v.advance_to(60_000, &r, &mut io).stall,
        Some(VatStall::Space(vec![("*".into(), 1)]))
    );
    assert_eq!(io.have_item("base:tailings"), 100);
    io.space = Capacity(10);
    v.advance_to(60_000, &r, &mut io);
    assert_eq!(io.have_item("base:tailings"), 96);
}

#[test]
fn incubator_ten_minutes_per_tube() {
    let e = entry("base:incubator_t2");
    let rs = e["fields"]["recipes"].as_array().unwrap();
    assert_eq!(rs.len(), 4);
    for rec in rs {
        assert_eq!(
            (&rec["ms"], &rec["unit"]),
            (&600_000.into(), &"quarter".into())
        );
        assert_eq!(
            (&rec["inputs"][0][1], &rec["inputs"][1][1]),
            (&4.into(), &1.into())
        );
    }
    // 1 份果泥加 1/4 份蜂蜜得一管；3 管需果泥 12、蜂蜜 3（均以 1/4 份计）。
    assert_eq!(
        incubation_cost(3),
        Incubation {
            puree_quarters: 12,
            honey_quarters: 3
        }
    );
    assert_eq!(tubes_done(1_000, 600_999), 0);
    assert_eq!(tubes_done(1_000, 601_000), 1);
    assert_eq!(tubes_done(0, 1_800_000), 3);
}
