//! 废料焚烧玩法验收：读分片，驱动 `power_waste_to_power` 公开接口。
//! 期望值按 Issue 说明列手工推导（例如 300 × 40% = 120），不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_reactor::power_waste_to_power::*;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-waste-to-power/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(s: &Shard, id: &str, key: &str) -> u64 {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].as_u64().unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-waste-to-power").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 9);
    for id in [
        INCINERATOR_ID,
        LARGE_CONTROLLER_ID,
        LARGE_LINER_ID,
        ASH_ID,
        FIREBRICK_ID,
    ] {
        assert!(s.entries.iter().any(|e| e.id == id), "{id}");
    }
}

#[test]
fn shard_numbers_match_description() {
    let s = shard();
    let i = "base:incinerator_t1";
    assert_eq!(
        (num(&s, i, "output_cap"), num(&s, i, "efficiency_pct")),
        (30, 40)
    );
    assert_eq!(num(&s, i, "solids_per_ash"), 10);
    let l = "base:incinerator_large_controller_t3";
    assert_eq!(num(&s, l, "output_cap_per_port"), 270);
    assert_eq!(num(&s, l, "efficiency_pct"), 55);
    for (id, heat, per) in [
        ("base:straw", 80, 1),
        ("base:tar_residue", 300, 1),
        ("base:plastic_scrap", 600, 1),
        ("base:waste_solvent", 200, 100),
    ] {
        assert_eq!(num(&s, id, "heat"), heat);
        assert_eq!(num(&s, id, "heat_per"), per);
        let e = s.entries.iter().find(|e| e.id == id).unwrap();
        // 两台设备的配方电量等于热值乘效率。
        assert_eq!(e.fields["recipes"][0]["energy_units"], heat * 40 / 100);
        assert_eq!(e.fields["recipes"][1]["energy_units"], heat * 55 / 100);
    }
}

#[test]
fn caps_and_efficiency() {
    assert_eq!(output_cap(INCINERATOR, 1), 30);
    assert_eq!(output_cap(LARGE_INCINERATOR, 1), 270);
    assert_eq!(output_cap(LARGE_INCINERATOR, 4), 1_080);
    assert_eq!(
        (INCINERATOR.efficiency_pct, LARGE_INCINERATOR.efficiency_pct),
        (40, 55)
    );
    assert_eq!((INCINERATOR.tier, LARGE_INCINERATOR.tier), (1, 3));
}

#[test]
fn heat_values_follow_description() {
    let straw = waste("base:straw").unwrap();
    assert_eq!((straw.heat, straw.per), (80, 1));
    assert_eq!(energy_units(INCINERATOR, straw, 1), 32); // 80 × 40%
    assert_eq!(
        energy_units(INCINERATOR, waste("base:plastic_scrap").unwrap(), 1),
        240
    );
    assert_eq!(
        energy_units(LARGE_INCINERATOR, waste("base:tar_residue").unwrap(), 1),
        165
    );
    // 废溶剂 200 / 100 毫升：250 毫升在焚烧炉里 500 × 40% = 200 单位。
    let solvent = waste("base:waste_solvent").unwrap();
    assert_eq!(energy_units(INCINERATOR, solvent, 250), 200);
    assert_eq!(energy_units(LARGE_INCINERATOR, solvent, 100), 110);
}

#[test]
fn tar_residue_run_and_ash() {
    // 25 份焦油渣，热值 7,500，效率 40%：每份 120，共 3,000；负载 30 即 100 秒。
    let run = burn(INCINERATOR, 1, "base:tar_residue", 25, 0).unwrap();
    assert_eq!(run.energy_units, 3_000);
    assert_eq!(run.ms, 100_000);
    assert_eq!((run.ash, run.ash_carry), (2, 5));
    // 余下 5 份的计数带到下一次，再烧 5 份凑满 10 份出灰。
    let next = burn(INCINERATOR, 1, "base:tar_residue", 5, run.ash_carry).unwrap();
    assert_eq!((next.ash, next.ash_carry), (1, 0));
    assert_eq!(next.ms, 20_000);
}

#[test]
fn liquid_waste_makes_no_ash() {
    let run = burn(INCINERATOR, 1, "base:waste_solvent", 500, 3).unwrap();
    assert_eq!(run.energy_units, 400);
    assert_eq!((run.ash, run.ash_carry), (0, 3));
}

#[test]
fn large_incinerator_scales_with_ports() {
    // 10 份焦油渣：1,650 单位；3 个口 810/秒，1,650 ÷ 810 = 2.037 秒，向上取整 2,038 毫秒。
    let run = burn(LARGE_INCINERATOR, 3, "base:tar_residue", 10, 0).unwrap();
    assert_eq!(run.energy_units, 1_650);
    assert_eq!(run.ms, 2_038);
    assert_eq!((run.ash, run.ash_carry), (1, 0));
}

#[test]
fn rejects_non_combustible_and_no_port() {
    assert_eq!(
        burn(INCINERATOR, 1, "base:stone_dust", 1, 0),
        Err(BurnError::NotCombustible)
    );
    assert_eq!(
        burn(INCINERATOR, 1, ASH_ID, 1, 0),
        Err(BurnError::NotCombustible)
    );
    assert!(waste(FIREBRICK_ID).is_none());
    assert_eq!(
        burn(LARGE_INCINERATOR, 0, "base:straw", 1, 0),
        Err(BurnError::NoPort)
    );
}

#[test]
fn burning_is_deterministic_and_idle_is_free() {
    let a = burn(INCINERATOR, 1, "base:straw", 7, 4).unwrap();
    let b = burn(INCINERATOR, 1, "base:straw", 7, 4).unwrap();
    assert_eq!(a, b);
    assert_eq!((a.ash, a.ash_carry), (1, 1));
    let z = burn(INCINERATOR, 1, "base:straw", 0, 4).unwrap();
    assert_eq!((z.energy_units, z.ms, z.ash, z.ash_carry), (0, 0, 0, 4));
}
