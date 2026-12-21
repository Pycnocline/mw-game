//! 终局组件一组玩法验收：读分片，驱动 `endgame_cls_component_1` 与已有的核心、熔炉、收集器。
//! 期望值按登记册说明列与材料表手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_endgame::archive::Collector;
use mw_endgame::endgame_cls_component_1::*;
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::star_forge::{Bay, Forge, Recipe};
use serde_json::json;

const GROUP: &str = "endgame-cls-component-1";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/endgame-cls-component-1/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(s: &'a Shard, id: &str) -> &'a mw_content::ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 33);
}

#[test]
fn alloy_forms_carry_material_table_micro_units() {
    let s = shard();
    // 工业核心篇材料表：粉、锭、板 120，碎粉 30，杆、线 60，管 240，齿轮 360。
    let table = [
        ("dust", 120),
        ("tiny_dust", 30),
        ("ingot", 120),
        ("plate", 120),
        ("rod", 60),
        ("wire", 60),
        ("gear", 360),
        ("tube", 240),
    ];
    for (alloy, tier) in [("stellar", 7), ("catalyst", 6), ("primal", 7)] {
        for (form, micro) in table {
            let e = entry(&s, &format!("base:{alloy}_alloy_{form}"));
            assert_eq!(e.tier, Some(tier));
            assert_eq!(e.fields["micro"], json!(micro));
        }
    }
    let by_form: Vec<(&str, u32)> = Form::ALL.iter().map(|f| (f.suffix(), f.micro())).collect();
    assert_eq!(by_form, table.to_vec());
    assert_eq!(
        Alloy::Primal.item_id(Form::TinyDust),
        "base:primal_alloy_tiny_dust"
    );
}

#[test]
fn form_conversions_conserve_micro_units() {
    use Form::*;
    // 手工锤板：3 锭 = 360 微份 = 2 板 240 + 4 碎粉 120。
    assert!(conserves(&[(Ingot, 3)], &[(Plate, 2), (TinyDust, 4)]));
    // 手工齿轮：4 板 480 = 1 齿轮 360 + 4 碎粉 120。
    assert!(conserves(&[(Plate, 4)], &[(Gear, 1), (TinyDust, 4)]));
    // 车床：1 锭 120 = 2 杆 120。
    assert!(conserves(&[(Ingot, 1)], &[(Rod, 2)]));
    // 4 份碎粉合成 1 份粉。
    assert!(conserves(&[(TinyDust, 4)], &[(Dust, 1)]));
    assert!(!conserves(&[(Ingot, 1)], &[(Plate, 2)]));
}

#[test]
fn process_tiers_follow_register_text() {
    let s = shard();
    assert_eq!(
        entry(&s, "base:stellar_alloy_ingot").fields["process_tier"],
        json!(7)
    );
    assert_eq!(
        entry(&s, "base:catalyst_alloy_ingot").fields["process_tier"],
        json!(6)
    );
    assert_eq!(
        entry(&s, "base:primal_alloy_ingot").fields["process_tier"],
        json!(7)
    );
    assert_eq!(
        (
            Alloy::Stellar.tier(),
            Alloy::Catalyst.tier(),
            Alloy::Primal.tier()
        ),
        (7, 6, 7)
    );
}

#[test]
fn core_fuel_burns_ten_k_squared_per_minute() {
    let s = shard();
    let per_level = &entry(&s, "base:star_core_fuel").fields["burn_per_min_by_level"];
    assert_eq!(*per_level, json!([10, 40, 90, 160, 250]));
    for (k, per_min) in [(1u8, 10u64), (2, 40), (3, 90), (4, 160), (5, 250)] {
        assert_eq!(fuel_per_minute(k), per_min);
    }
    // 燃烧档 2：点火费 100，再供 40 份，烧满 60 秒耗 40 份，库存恰好归零但仍点着。
    let perks = Perks::default();
    let mut core = Core::new();
    core.feed(140);
    core.ignite(2, &perks).unwrap();
    assert_eq!(core.burn(60_000, &perks), 60_000);
    assert_eq!(core.burned(), 40);
    assert_eq!(core.stock(), 0);
    // 燃烧档 3 烧 30 秒耗 45 份。
    let mut core = Core::new();
    core.feed(145);
    core.ignite(3, &perks).unwrap();
    core.burn(30_000, &perks);
    assert_eq!(core.burned(), 45);
    assert_eq!(runtime_ms(160, 2), Some(240_000));
    assert_eq!(runtime_ms(5, 0), None);
}

#[test]
fn particles_feed_the_fuel_synthesis() {
    let s = shard();
    let p = entry(&s, "base:stellar_particle");
    assert!(p.provisional);
    assert_eq!(p.fields["collector_ms"], json!(300_000));
    // 单台收集器运行 3,600 秒得到 12 份微粒。
    let mut c = Collector::new(1);
    let particles = c.advance(3_600_000, true);
    assert_eq!(particles, 12);
    // 12 份微粒配 1,200 份原料 → 600 份燃料，恰好够燃烧档 1 烧一小时（10 份/分钟 × 60）。
    let r = synthesize(1_200, particles);
    assert_eq!(
        (r.batches, r.fuel, r.feedstock_left, r.particles_left),
        (12, 600, 0, 0)
    );
    assert_eq!(runtime_ms(r.fuel, 1), Some(3_600_000));
    // 原料不足 100 份凑不出一批，微粒不够时按微粒算。
    assert_eq!(synthesize(99, 5).batches, 0);
    let r = synthesize(1_000, 3);
    assert_eq!((r.batches, r.fuel, r.feedstock_left), (3, 150, 700));
    // t7 前体每 1,000 毫升耗 1 份微粒，t4 到 t6 不耗。
    assert_eq!(precursor_particles(7, 5_000), 5);
    assert_eq!(precursor_particles(6, 5_000), 0);
    let recipe = &entry(&s, "base:star_core_fuel").fields["recipes"][0];
    assert_eq!(
        recipe["inputs"],
        json!([
            ["base:star_fuel_feedstock", 100],
            ["base:stellar_particle", 1]
        ])
    );
    assert_eq!(recipe["outputs"], json!([["base:star_core_fuel", 50]]));
}

#[test]
fn smelt_bay_hot_ingots_must_go_to_cooling() {
    let s = shard();
    let e = entry(&s, "base:stellar_alloy_ingot");
    assert_eq!(e.fields["hot"], json!(true));
    // 燃烧档 1 核温 7,000 度，熔炼舱并行 4：4 批 × 30 秒同时开工，30 秒后全部完成。
    let mut f = Forge::new(&[Bay::Smelt]);
    assert!(f.order(
        0,
        4,
        Recipe {
            temp: 7_000,
            time_ms: 30_000
        }
    ));
    f.core.feed(105);
    f.core.ignite(1, &f.perks).unwrap();
    f.advance(30_000);
    assert_eq!(f.chambers[0].order.as_ref().unwrap().done, 4);
    // 热锭送普通仓库被拒，送冷却位通过；冷锭与其他合金不受限。
    assert_eq!(
        route(Alloy::Stellar, Form::Ingot, Dest::Storage),
        Err(RouteError::HotIngot)
    );
    assert_eq!(route(Alloy::Stellar, Form::Ingot, Dest::Cooling), Ok(()));
    assert_eq!(route(Alloy::Stellar, Form::Plate, Dest::Storage), Ok(()));
    assert_eq!(route(Alloy::Catalyst, Form::Ingot, Dest::Storage), Ok(()));
}
