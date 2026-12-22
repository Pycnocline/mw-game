//! 终局组件二组玩法验收：读分片，驱动 `endgame_cls_component_2` 与储能塔、解析炉。
//! 期望值按登记册说明列与终局设计手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_endgame::endgame_cls_component_2::*;
use mw_endgame::resolver::{Blocked, Intake, Resolver, Rings, Yield};
use mw_endgame::vault_tower::{LayerError, Tower};
use serde_json::json;

const GROUP: &str = "endgame-cls-component-2";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/endgame-cls-component-2/shard.json"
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
    assert_eq!(s.entries.len(), 21);
}

#[test]
fn stabilizer_core_gates_layer_eight() {
    let s = shard();
    let e = entry(&s, "base:primal_stabilizer_core");
    assert_eq!(e.tier, Some(7));
    assert!(e.fields["final_stage_of"]
        .as_array()
        .unwrap()
        .contains(&json!("vault_layer_8")));
    // 前 7 层不需要稳定芯：从 3 层加到 7 层。
    let mut t = Tower::new(3, 0);
    for want in 4..=7 {
        add_layer(&mut t, false).unwrap();
        assert_eq!(t.layers(), want);
    }
    // 第 8 层没有稳定芯被拒绝，塔不变；有则成功，容量 = 10 亿 × 4^7。
    assert_eq!(
        add_layer(&mut t, false),
        Err(AddLayerError::NeedStabilizerCore)
    );
    assert_eq!(t.layers(), 7);
    add_layer(&mut t, true).unwrap();
    assert_eq!(t.layers(), 8);
    assert_eq!(t.capacity(), 16_384_000_000_000);
    // 已到最高层，塔自己拒绝。
    assert_eq!(
        add_layer(&mut t, true),
        Err(AddLayerError::Tower(LayerError::AtMax))
    );
}

#[test]
fn primal_cores_cost_particles_and_crystals() {
    let s = shard();
    // 每件另耗微粒 4 份；稳定芯与汇聚芯另耗星痕结晶各 2 枚（#632 说明列），环芯与单元芯不耗。
    let expect = [
        ("base:primal_ring_core", 0),
        ("base:primal_stabilizer_core", 2),
        ("base:primal_converge_core", 2),
        ("base:primal_cell_core", 0),
    ];
    for (core, (id, crystals)) in PrimalCore::ALL.iter().zip(expect) {
        assert_eq!(core.item_id(), id);
        assert_eq!(core.particles(), 4);
        assert_eq!(core.crystals(), crystals);
        let e = entry(&s, id);
        assert!(e.provisional);
        assert_eq!(e.fields["particles_per_core"], json!(4));
        assert_eq!(e.fields["star_mark_crystals"], json!(crystals));
    }
    // 三级环需要环芯，二级不需要；单元芯在第 n 个之后才需要。
    assert!(ring_needs_core(3) && !ring_needs_core(2));
    assert!(!cell_needs_core(4, 4) && cell_needs_core(5, 4));
    assert_eq!(
        entry(&s, "base:primal_cell_core").fields["threshold_n"],
        json!("pending")
    );
}

#[test]
fn drill_and_sample_tiers_line_up() {
    let s = shard();
    for t in 1..=7u8 {
        let d = entry(&s, &format!("base:core_drill_t{t}"));
        let r = entry(&s, &format!("base:region_sample_t{t}"));
        assert_eq!((d.tier, r.tier), (Some(t), Some(t)));
        assert_eq!(d.fields["takes_sample_tier"], json!(t));
        assert_eq!(r.fields["level"], json!(t));
        assert_eq!(r.fields["copyable"], json!(false));
        assert_eq!(drill_item_id(t).unwrap(), format!("base:core_drill_t{t}"));
        assert_eq!(
            sample_item_id(t).unwrap(),
            format!("base:region_sample_t{t}")
        );
    }
    assert!(drill_can_take(4, 4) && drill_can_take(4, 2));
    assert!(!drill_can_take(4, 5));
    assert!(!drill_can_take(0, 1) && !drill_can_take(8, 8));
    assert_eq!(sample_item_id(8), None);
}

#[test]
fn sample_level_gates_the_resolver() {
    let yields = vec![Yield {
        item: 10,
        full: 100,
    }];
    assert!(sample_kind(8, 1, yields.clone()).is_none());
    // 结构等级 3 处理等级 3 的样本：一级压缩环每批耗 1 份，满额 100 × 700‰ = 70。
    let kind = sample_kind(3, 1, yields.clone()).unwrap();
    let rings = Rings::new(1, 0, 0).unwrap();
    let mut r = Resolver::new(rings, 3, kind);
    let intake = Intake {
        samples: 1,
        working_ml: 100_000,
        out_space_ml: 80_000,
    };
    r.start(&intake).unwrap();
    let (_, batch) = r.advance(600_000, true);
    assert_eq!(batch.unwrap().products, vec![(10, 70)]);
    // 等级 5 的样本，结构等级只有 3：写明差几级，不开工。
    let hard = sample_kind(5, 2, yields).unwrap();
    let r = Resolver::new(rings, 3, hard);
    assert_eq!(
        r.check(&intake),
        Err(Blocked::LevelTooLow { need: 5, have: 3 })
    );
}

#[test]
fn lattice_and_flask_follow_register_text() {
    let s = shard();
    let ingot = entry(&s, "base:dense_lattice_ingot");
    let plate = entry(&s, "base:dense_lattice_plate");
    assert_eq!((ingot.tier, plate.tier), (Some(7), Some(7)));
    assert_eq!(ingot.fields["category"], json!("crystal"));
    // 材料表：晶体锭与板各 120 微份。
    assert_eq!(
        (ingot.fields["micro"].clone(), plate.fields["micro"].clone()),
        (json!(120), json!(120))
    );
    let flask = entry(&s, "base:catalyst_hand_flask");
    assert_eq!(flask.tier, Some(4));
    assert_eq!(flask.fields["capacity_ml"], json!("pending"));
}
