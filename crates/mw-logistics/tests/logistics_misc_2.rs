//! 物流零散条目 2 内容组玩法验收：读分片，驱动 `logistics_misc_2`。
//! 期望值按 Issue 说明列手工推导：粗管用料 3 倍、每段一包最多 8 件、粗流体管通过量 4 倍、
//! 四路流体管每条为标准管一半、遥接口每窗口 32 件或 4,000 毫升、箱子 36/54/72 格。

use mw_logistics::belt::Line;
use mw_logistics::fluid::FluidSegment;
use mw_logistics::logistics_misc_2::*;
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_logistics::Stack;
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里 `"<组>": [ ... ]` 数组内的全部字符串。
fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&data("shards/logistics-misc-2/shard.json"));
    let plan = plan_ids(&data("shard-plan.json"), "logistics-misc-2");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 42);
    assert!(std::path::Path::new(&format!(
        "{}/../mw-content/data/shards/logistics-misc-2/README.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .is_file());
}

#[test]
fn shard_records_description_numbers() {
    let t = data("shards/logistics-misc-2/shard.json");
    assert!(entry_text(&t, "base:pipe_wide_t0").contains("\"packet_max\": 8"));
    assert!(entry_text(&t, "base:fluid_pipe_wide_t3").contains("\"throughput_factor\": 4"));
    assert!(entry_text(&t, "base:fluid_pipe_quad_t0").contains("\"channels\": 4"));
    assert!(entry_text(&t, "base:remote_port").contains("\"items_per_window\": 32"));
    assert!(entry_text(&t, "base:chest_t3").contains("\"slots\": 72"));
    assert!(entry_text(&t, "base:pipe_wide_sealed_t2").contains("\"saves_progress\": true"));
}

fn metal(tier: u32) -> Material {
    Material {
        class: Class::Metal,
        tier,
    }
}

#[test]
fn wide_item_pipe_carries_eight_at_the_standard_pace() {
    assert_eq!(wide_material_cost(4), 12);
    for t in 0..8u8 {
        let w = wide_item_segment(t);
        let s = TierRules.item_segment(metal(u32::from(t)), Size::Standard);
        assert_eq!(w.packet, 8);
        assert_eq!(s.packet, 4);
        assert_eq!(w.service_ms, s.service_ms);
    }
    assert!(scatters_on_break(false) && !scatters_on_break(true));
}

#[test]
fn a_wide_line_delivers_a_packet_of_eight() {
    let mut line = Line::new(vec![wide_item_segment(0); 2]);
    let (mut src, mut dst) = (Chest::new(1, 64), Chest::new(1, 64));
    src.give(Stack { item: 1, count: 8 });
    line.advance(5_000, &mut src, &mut dst);
    assert_eq!(dst.total(), 8, "one packet carries all eight");
    assert_eq!(src.total(), 0);
}

#[test]
fn wide_fluid_pipe_is_four_times_the_standard() {
    for t in 0..8u8 {
        let s = FluidSegment::tier(u32::from(t));
        let w = wide_fluid_segment(t);
        assert_eq!(w.rate_ml_per_s, s.rate_ml_per_s * 4);
        assert_eq!(w.capacity_ml, s.capacity_ml * 4);
    }
    // 手算：t0 标准 1,000 毫升每秒，粗管 4,000。
    assert_eq!(wide_fluid_segment(0).rate_ml_per_s, 4_000);
}

#[test]
fn quad_channels_are_half_and_isolated() {
    assert_eq!(quad_channel_segment(0).rate_ml_per_s, 500);
    assert_eq!(quad_channel_segment(3).rate_ml_per_s, 2_000);
    let mut quad = QuadLine::new(0, 2);
    let mut a = Tank::new(5_000);
    a.fill(1, 5_000).unwrap();
    let mut b = Tank::new(5_000);
    b.fill(2, 5_000).unwrap();
    let (mut ra, mut rb) = (Tank::new(5_000), Tank::new(5_000));
    quad.channel(0).unwrap().advance(2_000, &mut a, &mut ra);
    quad.channel(1).unwrap().advance(2_000, &mut b, &mut rb);
    // 两条通道各走各的液体，互不混合；每条每秒 500 毫升，两段管有约 100 毫秒延迟。
    assert_eq!(ra.contents().map(|c| c.0), Some(1));
    assert_eq!(rb.contents().map(|c| c.0), Some(2));
    assert!(ra.amount() > 800 && ra.amount() <= 1_000, "{}", ra.amount());
    assert!(quad.channel(4).is_none());
}

fn chip(face: u8) -> Locator {
    Locator {
        entity: 7,
        zone: 2,
        cell: [1, 2, 3],
        face,
    }
}

#[test]
fn locator_chip_locates_but_does_not_authorize() {
    assert_eq!(
        RemotePort::bind(chip(0), false, 1_000),
        Err(BindError::NotAuthorized)
    );
    assert_eq!(
        RemotePort::bind(chip(6), true, 1_000),
        Err(BindError::BadFace)
    );
    let p = RemotePort::bind(chip(5), true, 1_000).unwrap();
    assert_eq!(p.target().zone, 2);
}

#[test]
fn remote_port_budget_per_window() {
    let mut p = RemotePort::bind(chip(1), true, 1_000).unwrap();
    assert_eq!(p.take_items(0, 1, 20), 20);
    assert_eq!(p.take_items(999, 1, 20), 12);
    assert_eq!(p.take_items(1_000, 1, 40), 32);
    assert_eq!(p.take_fluid(1_100, 3, 5_000), 4_000);
    assert_eq!(p.take_fluid(1_900, 3, 1), 0);
    assert_eq!(p.take_fluid(2_000, 3, 1), 1);
}

#[test]
fn chest_tiers_and_in_place_upgrade() {
    assert_eq!(
        [0, 1, 2, 3, 4].map(chest_slots),
        [Some(24), Some(36), Some(54), Some(72), None]
    );
    assert!(can_seal(3) && !can_seal(2));
    let mut wood = Chest::new(24, 64);
    wood.set_slot(0, Some(Stack { item: 1, count: 50 }));
    wood.set_slot(23, Some(Stack { item: 2, count: 9 }));
    assert!(upgrade_chest(&wood, 1, 64).is_none(), "wrong kit");
    let copper = upgrade_chest(&wood, 0, 64).unwrap();
    assert_eq!(copper.slots().len(), 36);
    assert_eq!(copper.slots()[0], Some(Stack { item: 1, count: 50 }));
    assert_eq!(copper.slots()[23], Some(Stack { item: 2, count: 9 }));
    assert_eq!(copper.total(), wood.total());
    let iron = upgrade_chest(&copper, 1, 64).unwrap();
    let steel = upgrade_chest(&iron, 2, 64).unwrap();
    assert_eq!(steel.slots().len(), 72);
    assert!(upgrade_chest(&steel, 3, 64).is_none());
}
