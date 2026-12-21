//! 冶炼结构蓝图的耗材口、排放口与炉衬上限（暂定布局）。期望值按分片规则手算，不取自被测实现。

use mw_content::load_shard;
use mw_structure::industry_structures_2::preview;
use mw_structure::smelter_blueprint::*;
use mw_structure::{check, Blueprint, Check, Facing, PortKind};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (i, n) in smelter_block_names().iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    reg
}

/// 按蓝图投影搭一座三节结构，每格取第一个允许的方块（可空的口位搭成口）。
fn build(reg: &Registry, w: &mut World, bp: &Blueprint, at: BlockPos) {
    for cx in -2..=2 {
        for cz in -2..=2 {
            w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    w.drain_events();
    for c in preview(bp, at, Facing::North, 3) {
        w.set_block(c.pos, c.allowed[0]);
    }
    w.set_block(at, reg.lookup("base:smelter_controller_t1").unwrap());
}

#[test]
fn supply_and_exhaust_cells_may_stay_empty_and_are_ports_only_when_built() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (World::new(), BlockPos::new(2, 10, 2));
    build(&reg, &mut w, &bp, at);
    let (supply, exhaust) = (
        BlockPos::new(at.x - 1, at.y, at.z),
        BlockPos::new(at.x - 1, at.y + 1, at.z),
    );
    assert_eq!(w.block(supply), reg.lookup(SUPPLY_BLOCK));
    assert_eq!(w.block(exhaust), reg.lookup(EXHAUST_BLOCK));
    let kinds = |w: &World| match check(&bp, at, w) {
        Check::Formed(f) => f.ports.iter().map(|p| p.1).collect::<Vec<_>>(),
        Check::Broken(_) => panic!("应当成形"),
    };
    assert!(kinds(&w).contains(&PortKind::Supply) && kinds(&w).contains(&PortKind::Exhaust));
    // 空着照旧成形，只是没有这两个口。
    w.set_block(supply, AIR);
    w.set_block(exhaust, AIR);
    let k = kinds(&w);
    assert!(!k.contains(&PortKind::Supply) && !k.contains(&PortKind::Exhaust));
    // 放别的方块不行：这两格只收对应的口方块或空气。
    w.set_block(supply, reg.lookup("base:shell_t1").unwrap());
    assert!(matches!(check(&bp, at, &w), Check::Broken(_)));
}

#[test]
fn the_liner_slot_limits_come_from_the_structures_two_shard() {
    // 炉衬格按分片 industry-structures-2 的炉衬最高炉温（毫度）限制目标：2,000、3,000、4,500 度。
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/industry-structures-2/shard.json"
    );
    let s = load_shard(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (tier, deg) in [(1u8, 2000u64), (2, 3000), (3, 4500)] {
        let e = s
            .entries
            .iter()
            .find(|e| e.id == format!("base:liner_t{tier}"))
            .unwrap();
        assert_eq!(e.fields["max_mdeg"].as_u64(), Some(deg * 1000));
        assert_eq!(
            mw_structure::industry_structures_2::liner_max_mdeg(tier),
            Some(deg as u32 * 1000)
        );
    }
}
