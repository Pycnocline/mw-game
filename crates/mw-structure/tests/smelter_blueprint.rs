//! 冶炼结构蓝图（暂定布局）：成形段数、工位、朝向与缺格。期望值按分片规则手算，不取自被测实现。

use mw_content::{load_shard, ShardEntry};
use mw_structure::industry_structures_1::chamber_stations;
use mw_structure::industry_structures_2::{controllers_of, preview};
use mw_structure::smelter_blueprint::*;
use mw_structure::{check, Blueprint, Check, Facing, PortKind};
use mw_world::{
    BlockAccess, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, World, AIR,
};

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (i, n) in smelter_block_names().iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    reg
}

fn world() -> World {
    let mut w = World::new();
    for cx in -2..=2 {
        for cz in -2..=2 {
            w.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    w.drain_events();
    w
}

/// 按蓝图投影搭一座 `n` 节的结构，控制器取 `controller`，外壳和能量口取各自第一个允许的方块。
fn build(
    reg: &Registry,
    w: &mut World,
    bp: &Blueprint,
    at: BlockPos,
    facing: Facing,
    n: u32,
    controller: &str,
) {
    for c in preview(bp, at, facing, n) {
        w.set_block(c.pos, c.allowed[0]);
    }
    w.set_block(at, reg.lookup(controller).unwrap());
}

fn shard_entry(id: &str) -> ShardEntry {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/industry-structures-1/shard.json"
    );
    let s = load_shard(&std::fs::read_to_string(path).unwrap()).unwrap();
    s.entries.into_iter().find(|e| e.id == id).unwrap()
}

#[test]
fn the_blueprint_takes_the_four_controllers_and_the_shard_chamber_range() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    // 蓝图表：冶炼蓝图控制器一至四档。
    assert_eq!(bp.controllers.len(), 4);
    assert_eq!(
        controllers_of(SMELTER_BLUEPRINT_ITEM),
        ["t1", "t2", "t3", "t4"].map(|t| format!("base:smelter_controller_{t}"))
    );
    let t = bp.telescope.as_ref().unwrap();
    let chamber = shard_entry(CHAMBER_BLOCK);
    assert_eq!((t.min as u64, t.max as u64), (3, 7));
    assert_eq!(chamber.fields["segment_min"].as_u64(), Some(3));
    assert_eq!(chamber.fields["segment_max"].as_u64(), Some(7));
}

#[test]
fn three_to_seven_chambers_form_with_the_stations_the_shard_rule_gives() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    // 3 节 1 个工位，每多 2 节加 1 个：3、4 节 1 个，5、6 节 2 个，7 节 3 个。
    for (n, stations) in [(3, 1), (4, 1), (5, 2), (6, 2), (7, 3)] {
        let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
        build(
            &reg,
            &mut w,
            &bp,
            at,
            Facing::North,
            n,
            "base:smelter_controller_t2",
        );
        let Check::Formed(f) = check(&bp, at, &w) else {
            panic!("{n} 节应成形");
        };
        assert_eq!(f.segments, n);
        assert_eq!(chamber_stations(f.segments), Some(stations));
        // 控制器 1，侧面外壳 3，能量口 1，每节炉膛 1 加外壳 4，端盖 1，再加耗材口与排放口两个口位，
        // 以及排放口上方烟囱两格外壳（搭满）。
        assert_eq!(f.cells.len() as u32, 1 + 3 + 1 + 5 * n + 1 + 2 + 2);
        // 口位四个：能量口，加背面、端盖两个兼作壳格的物料口位与控制器上方的流体入口位
        // （预览里口方块排第一，这里搭成口）。
        let mut kinds: Vec<_> = f.ports.iter().map(|p| p.1).collect();
        kinds.sort();
        assert_eq!(
            kinds,
            [
                PortKind::ItemIn,
                PortKind::ItemOut,
                PortKind::FluidIn,
                PortKind::Power,
                PortKind::Supply,
                PortKind::Exhaust
            ]
        );
        let at_of = |k| f.ports.iter().find(|p| p.1 == k).unwrap().0;
        assert_eq!(at_of(PortKind::ItemIn), BlockPos::new(at.x, at.y, at.z - 1));
        // 流体入口在控制器正上方，不随朝向转。
        assert_eq!(
            at_of(PortKind::FluidIn),
            BlockPos::new(at.x, at.y + 1, at.z)
        );
        // 耗材口在控制器背向炉膛一侧，排放口在它上方，都不随朝向以外的量变化。
        assert_eq!(at_of(PortKind::Supply), BlockPos::new(at.x - 1, at.y, at.z));
        assert_eq!(
            at_of(PortKind::Exhaust),
            BlockPos::new(at.x - 1, at.y + 1, at.z)
        );
        // 端盖在最后一节之后：x 方向第 n + 1 格。
        assert_eq!(
            at_of(PortKind::ItemOut),
            BlockPos::new(at.x + n as Coord + 1, at.y, at.z)
        );
    }
}

#[test]
fn the_two_item_port_cells_also_take_a_plain_shell_so_old_structures_still_form() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(
        &reg,
        &mut w,
        &bp,
        at,
        Facing::North,
        3,
        "base:smelter_controller_t1",
    );
    let shell = reg.lookup("base:shell_t3").unwrap();
    let (back, cap) = (
        BlockPos::new(at.x, at.y, at.z - 1),
        BlockPos::new(at.x + 4, at.y, at.z),
    );
    for p in [back, cap] {
        assert_eq!(
            w.block(p),
            reg.lookup(if p == back {
                ITEM_IN_BLOCK
            } else {
                ITEM_OUT_BLOCK
            })
        );
        w.set_block(p, shell);
    }
    assert!(matches!(check(&bp, at, &w), Check::Formed(_)));
    // 两格都不能是空气：物料口位不是可选口。
    w.set_block(back, AIR);
    assert!(matches!(check(&bp, at, &w), Check::Broken(_)));
}

#[test]
fn too_few_or_too_many_chambers_do_not_form() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    for n in [2u32, 8] {
        let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
        // 蓝图只会投影 3 至 7 节：先搭最近的合法段数，再增删一节。
        let near = n.clamp(3, 7);
        build(
            &reg,
            &mut w,
            &bp,
            at,
            Facing::North,
            near,
            "base:smelter_controller_t1",
        );
        let chamber = reg.lookup(CHAMBER_BLOCK).unwrap();
        if n == 2 {
            // 两节炉膛加端盖：第 3 节的炉膛换成外壳，不够最少 3 节。
            let cap = reg.lookup("base:shell_t1").unwrap();
            w.set_block(BlockPos::new(at.x + 3, at.y, at.z), cap);
        } else {
            // 把 7 节的端盖换成炉膛：第 8 节没有外壳，不成形。
            w.set_block(BlockPos::new(at.x + 8, at.y, at.z), chamber);
        }
        assert!(matches!(check(&bp, at, &w), Check::Broken(_)), "{n} 节");
    }
}

#[test]
fn every_controller_tier_and_facing_forms_and_a_missing_cell_breaks() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    for ctl in controllers_of(SMELTER_BLUEPRINT_ITEM) {
        for facing in Facing::ALL {
            let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
            build(&reg, &mut w, &bp, at, facing, 4, &ctl);
            assert!(
                matches!(check(&bp, at, &w), Check::Formed(_)),
                "{ctl} {facing:?}"
            );
            // 拿掉能量口：能量口是必需的。
            let port = preview(&bp, at, facing, 4)
                .into_iter()
                .find(|c| {
                    c.allowed
                        .contains(&reg.lookup("base:port_energy_t1").unwrap())
                })
                .unwrap()
                .pos;
            w.set_block(port, AIR);
            assert!(matches!(check(&bp, at, &w), Check::Broken(_)));
        }
    }
}

#[test]
fn any_shell_tier_and_any_energy_port_tier_are_accepted() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(
        &reg,
        &mut w,
        &bp,
        at,
        Facing::North,
        3,
        "base:smelter_controller_t1",
    );
    w.set_block(
        BlockPos::new(at.x, at.y + 1, at.z),
        reg.lookup("base:shell_t7").unwrap(),
    );
    w.set_block(
        BlockPos::new(at.x, at.y, at.z + 1),
        reg.lookup("base:port_energy_t7").unwrap(),
    );
    assert!(matches!(check(&bp, at, &w), Check::Formed(_)));
}

#[test]
fn the_flue_is_optional_and_may_be_left_out() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(
        &reg,
        &mut w,
        &bp,
        at,
        Facing::North,
        3,
        "base:smelter_controller_t2",
    );
    // 烟囱在排放口（-1,1,0）之上两格；朝北时 -x 是控制器西侧，直接按偏移取格。
    let Check::Formed(full) = check(&bp, at, &w) else {
        panic!("搭满应成形");
    };
    let flue: Vec<_> = full
        .cells
        .iter()
        .filter(|c| c.y >= at.y + 2)
        .copied()
        .collect();
    assert_eq!(flue.len(), 2, "烟囱两格");
    for c in flue {
        w.set_block(c, AIR);
    }
    let Check::Formed(bare) = check(&bp, at, &w) else {
        panic!("没有烟囱也应成形");
    };
    // 可空格不论放没放都记在成形格里，所以格数不变。
    assert_eq!(bare.cells.len(), full.cells.len());
}
