//! 生存挖掘地面掉落扩展校验：多项产物、双份与超堆叠拆分、额外掉落、空清单、400 ms 延迟与满地原子拒绝。
#![allow(missing_docs)]

mod kit;

use kit::{Rig, ITEMS, ME, TARGET};
use mw_actions::{spec, OpKind};
use mw_items::ItemRegistry;
use mw_mod_terrain::BreakSpec;
use mw_runtime::action::{Place, Reason, Reject};

#[test]
fn multi_item_double_slab_and_stack_limit_split_spawn_on_ground_with_400ms_delay() {
    let spec_def = BreakSpec {
        name: "base:mixed".into(),
        hardness_ms: 100,
        tool: None,
        min_tier: 0,
        drops: vec![("slab".into(), 2), ("dirt".into(), 1), ("relic".into(), 3)],
        container: None,
    };
    let mut rig = Rig::new(spec_def, TARGET, None);
    let out = rig.break_at(TARGET).unwrap();
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
    assert!(rig.terrain.blocks.is_empty());
    assert_eq!(
        (
            rig.inv_count("slab"),
            rig.inv_count("dirt"),
            rig.inv_count("relic")
        ),
        (0, 0, 0)
    );
    let center = TARGET.map(|v| v as f32 + 0.5);
    assert_eq!(
        rig.piles(),
        vec![
            ("dirt".into(), 1, center, 400),
            ("relic".into(), 1, center, 400),
            ("relic".into(), 1, center, 400),
            ("relic".into(), 1, center, 400),
            ("slab".into(), 2, center, 400),
        ]
    );
    let mints: i64 = out
        .ledger
        .0
        .iter()
        .filter(|(_, p, _)| *p == Place::Mint(Reason::BlockDrop))
        .map(|(_, _, d)| -d)
        .sum();
    assert_eq!(mints, 6);
}

#[test]
fn grass_bonus_drop_spawns_alongside_base_drop_on_ground() {
    let reg = ItemRegistry::from_json(ITEMS).unwrap();
    let bonus_pos = (0..512)
        .map(|x| [x, 65, 2])
        .find(|p| {
            mw_sandbox::mapping::bonus_drop(&reg, "base:grass_tuft", *p) == Some("seed_wheat")
        })
        .expect("bonus seed pos");
    let spec_def = BreakSpec {
        name: "base:grass_tuft".into(),
        hardness_ms: 0,
        tool: None,
        min_tier: 0,
        drops: vec![("fiber".into(), 1)],
        container: None,
    };
    let mut rig = Rig::new(spec_def, bonus_pos, None);
    let out = rig.break_at(bonus_pos).unwrap();
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
    assert_eq!(
        (rig.inv_count("fiber"), rig.inv_count("seed_wheat")),
        (0, 0)
    );
    let center = bonus_pos.map(|v| v as f32 + 0.5);
    assert_eq!(
        rig.piles(),
        vec![
            ("fiber".into(), 1, center, 400),
            ("seed_wheat".into(), 1, center, 400),
        ]
    );
}

#[test]
fn empty_drop_list_spawns_nothing() {
    let spec_def = BreakSpec {
        name: "base:empty_block".into(),
        hardness_ms: 100,
        tool: None,
        min_tier: 0,
        drops: Vec::new(),
        container: None,
    };
    let mut rig = Rig::new(spec_def, TARGET, None);
    let out = rig.break_at(TARGET).unwrap();
    assert!(rig.terrain.blocks.is_empty() && rig.piles().is_empty() && out.ledger.0.is_empty());
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
}

#[test]
fn drop_cap_exceeded_rejects_atomically_without_wearing_tool_or_removing_block() {
    let spec_def = BreakSpec {
        name: "base:multi".into(),
        hardness_ms: 100,
        tool: None,
        min_tier: 0,
        drops: vec![("relic".into(), 2)],
        container: None,
    };
    let mut rig = Rig::new(spec_def, TARGET, Some("pick"));
    for _ in 0..511 {
        rig.drops.spawn([0.0, 65.0, 0.0], [0.0; 3], 0, 1, 0.0);
    }
    let before_tool = rig.players.core(ME).unwrap().active().held().unwrap();
    assert_eq!(
        rig.break_at(TARGET).unwrap_err(),
        Reject::Invalid("地面掉落已满")
    );
    assert!(rig.terrain.blocks.contains_key(&TARGET));
    assert_eq!(
        rig.players.core(ME).unwrap().active().held(),
        Some(before_tool)
    );
    assert_eq!(rig.drops.iter().count(), 511);
}
