//! 窑体蓝图：三圈耐火砖外壁成形，缺任何一格砖或能量口都不成形，观察窗可替侧壁中间一格，烟囱可空着也可砌上。
//! 预期按 `kiln_blueprint_json` 的布局手算：炉膛三格加三圈（每圈四格）外壁共 15 格砖，加能量口与控制器。

use mw_mod_structure::{kiln_blueprint_json, kiln_bricks};
use mw_structure::{check, Blueprint, Check};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(6, 4, 8);

fn registry(with_window: bool) -> Registry {
    let mut reg = Registry::new();
    let mut names = vec!["base:kiln_ctrl", "base:kiln_brick", "base:kiln_port"];
    if with_window {
        names.push("base:shell_window");
    }
    for (i, n) in names.into_iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    reg
}

fn built(reg: &Registry) -> (World, Blueprint) {
    let bp = Blueprint::from_json(&kiln_blueprint_json(), reg).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let id = |n: &str| reg.lookup(n).unwrap();
    for d in kiln_bricks() {
        w.set_block(O.offset(d), id("base:kiln_brick"));
    }
    w.set_block(O.offset([-1, 0, 0]), id("base:kiln_port"));
    w.set_block(O, id("base:kiln_ctrl"));
    (w, bp)
}

fn formed(w: &World, bp: &Blueprint) -> bool {
    matches!(check(bp, O, w), Check::Formed(_))
}

#[test]
fn the_kiln_needs_all_fifteen_bricks_and_its_port() {
    let reg = registry(false);
    let (mut w, bp) = built(&reg);
    assert_eq!(kiln_bricks().len(), 15);
    assert!(formed(&w, &bp));
    let brick = reg.lookup("base:kiln_brick").unwrap();
    for d in kiln_bricks() {
        w.set_block(O.offset(d), AIR);
        assert!(!formed(&w, &bp), "缺砖 {d:?} 应不成形");
        w.set_block(O.offset(d), brick);
    }
    w.set_block(O.offset([-1, 0, 0]), AIR);
    assert!(!formed(&w, &bp), "缺能量口应不成形");
}

#[test]
fn the_chimney_is_optional_and_a_window_may_replace_a_side_brick() {
    let reg = registry(true);
    let (mut w, bp) = built(&reg);
    let id = |n: &str| reg.lookup(n).unwrap();
    for y in [2, 3] {
        w.set_block(O.offset([0, y, 0]), id("base:kiln_brick"));
    }
    assert!(formed(&w, &bp), "砌上烟囱照样成形");
    for side in [[1, 0, 1], [1, 0, -1]] {
        w.set_block(O.offset(side), id("base:shell_window"));
    }
    assert!(formed(&w, &bp), "侧壁中间一格换成观察窗照样成形");
    // 炉膛里的砖不能换窗：[1,0,0] 是炉膛内衬。
    w.set_block(O.offset([1, 0, 0]), id("base:shell_window"));
    assert!(!formed(&w, &bp));
    let _: BlockId = id("base:kiln_ctrl");
}

#[test]
fn foreign_blocks_in_the_chimney_cells_do_not_stop_the_kiln_forming() {
    // 窑搭进山坡：烟囱格被石头占着，窑照样成形；石头不算窑的一部分。烟囱在控制器上方 2、3 格。
    let reg = registry(false);
    let (mut w, bp) = built(&reg);
    let stone = BlockId(99);
    for y in [2, 3] {
        w.set_block(O.offset([0, y, 0]), stone);
    }
    let Check::Formed(f) = check(&bp, O, &w) else {
        panic!("烟囱格里是别的方块也应成形");
    };
    for y in [2, 3] {
        assert!(!f.cells.contains(&O.offset([0, y, 0])), "石头不属于窑体");
    }
    // 十五块砖、控制器与能量口共 17 格；被别的方块占着的两格烟囱不算。
    assert_eq!(f.cells.len(), 17);
}
