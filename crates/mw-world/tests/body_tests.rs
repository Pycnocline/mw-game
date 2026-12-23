//! 占好几格的整机：登记、转向、找主格、对不上时收拾。

use mw_world::body::{cells_of, home_of, mend, turned};
use mw_world::*;

struct Kit {
    reg: Registry,
    stone: BlockId,
    mill: BlockId,
}

/// 朝北时向东一格、向上一格，另有一格在正后方。
const CELLS: [[i32; 3]; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

fn kit() -> Kit {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mill = reg
        .register_body(BlockDef::solid("base:mill", 2), &CELLS)
        .unwrap();
    Kit { reg, stone, mill }
}

fn world() -> World {
    let mut w = World::new();
    for (x, y, z) in (0..8).map(|i| (-(i & 1), -((i >> 1) & 1), -(i >> 2))) {
        w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
    }
    w.drain_events();
    w
}

/// 反复收拾到没有新事件，返回倒掉的主格。
fn settle(w: &mut World, reg: &Registry) -> Vec<(BlockPos, BlockId)> {
    let mut fallen = Vec::new();
    loop {
        let events = w.drain_events();
        if events.is_empty() {
            return fallen;
        }
        fallen.extend(mend(w, reg, &events));
    }
}

fn filled(w: &World) -> usize {
    let span = || -4..5;
    let cells = span().flat_map(|x| span().flat_map(move |y| span().map(move |z| [x, y, z])));
    cells
        .filter(|c| w.block(BlockPos::new(c[0], c[1], c[2])) != Some(AIR))
        .count()
}

#[test]
fn placing_the_home_fills_the_rest_and_every_cell_finds_it() {
    let k = kit();
    for turn in 0..4u8 {
        let mut w = world();
        let home = BlockPos::new(0, 0, 0);
        let block = BlockId(k.mill.0 + u32::from(turn));
        w.set_block_with(home, block, &k.reg);
        assert!(settle(&mut w, &k.reg).is_empty());
        assert_eq!(filled(&w), 4);
        let cells: Vec<_> = cells_of(&k.reg, home, block).collect();
        for c in CELLS {
            assert!(cells.contains(&home.offset(turned(c, turn))));
        }
        for at in cells.into_iter().chain([home]) {
            assert_eq!(
                home_of(&w, &k.reg, at),
                Some((home, block)),
                "{turn} {at:?}"
            );
        }
    }
}

#[test]
fn losing_any_cell_takes_the_whole_machine_once() {
    let k = kit();
    let home = BlockPos::new(-1, 0, -1);
    for off in CELLS {
        let mut w = world();
        w.set_block_with(home, k.mill, &k.reg);
        settle(&mut w, &k.reg);
        w.set_block_with(home.offset(off), k.stone, &k.reg);
        assert_eq!(settle(&mut w, &k.reg), [(home, k.mill)]);
        assert_eq!(filled(&w), 1, "只剩放上去的石头");
    }
}

#[test]
fn turning_moves_the_cells_and_removing_clears_them() {
    let k = kit();
    let mut w = world();
    let home = BlockPos::new(0, 0, 0);
    w.set_block_with(home, k.mill, &k.reg);
    settle(&mut w, &k.reg);
    let south = BlockId(k.mill.0 + 2);
    w.set_block_with(home, south, &k.reg);
    assert!(settle(&mut w, &k.reg).is_empty());
    assert_eq!(filled(&w), 4);
    assert_eq!(
        home_of(&w, &k.reg, BlockPos::new(-1, 0, 0)),
        Some((home, south))
    );
    assert_eq!(home_of(&w, &k.reg, BlockPos::new(1, 0, 0)), None);
    w.set_block_with(home, AIR, &k.reg);
    assert!(settle(&mut w, &k.reg).is_empty());
    assert_eq!(filled(&w), 0);
}

#[test]
fn a_taken_cell_is_left_alone() {
    let k = kit();
    let mut w = world();
    let home = BlockPos::new(0, 0, 0);
    w.set_block_with(home.offset(CELLS[0]), k.stone, &k.reg);
    w.set_block_with(home, k.mill, &k.reg);
    assert!(settle(&mut w, &k.reg).is_empty());
    assert_eq!(w.block(home.offset(CELLS[0])), Some(k.stone));
    assert_eq!(filled(&w), 4);
}

#[test]
fn cells_out_of_reach_are_refused() {
    let mut reg = Registry::new();
    // 断开的、往下悬空的、离得太远的。
    let far: Vec<_> = (1..=body::SPAN + 1).map(|x| [x, 0, 0]).collect();
    for bad in [&[[4, 0, 0]][..], &[[0, 4, 0]], &[[0, -1, 0]], &far] {
        let def = BlockDef::solid("base:mill", 1);
        assert!(reg.register_body(def, bad).is_err(), "{bad:?}");
    }
}

/// 大件：每一格都退得回主格；拆任意一格，或一下炸掉一片，都整台收走，不留占位。
#[test]
fn a_big_machine_is_one_machine_from_any_cell() {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let span = |lo: i32, hi: i32| lo..=hi;
    let mut cells: Vec<_> = span(-7, 6)
        .flat_map(|x| span(0, 8).flat_map(move |y| span(0, 11).map(move |z| [x, y, z])))
        .collect();
    // 中间掏一条过道，绕着走也要能退回去。
    cells.retain(|c| !(c[2] == 5 && c[1] < 6));
    let def = BlockDef::solid("base:furnace", 2);
    let first = reg.register_body(def, &cells).unwrap();
    let count = |w: &World| {
        let all = span(-14, 14)
            .flat_map(|x| span(0, 9).flat_map(move |y| span(-14, 14).map(move |z| (x, y, z))));
        all.filter(|&(x, y, z)| w.block(BlockPos::new(coord(x), coord(y), coord(z))) != Some(AIR))
            .count()
    };
    let home = BlockPos::new(0, 0, 0);
    for turn in 0..4 {
        let block = BlockId(first.0 + turn);
        let placed = || {
            let mut w = World::new();
            for (x, y, z) in (0..8).map(|i| (-(i & 1), (i >> 1) & 1, -(i >> 2))) {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
            w.drain_events();
            w.set_block_with(home, block, &reg);
            assert!(settle(&mut w, &reg).is_empty());
            w
        };
        let w = placed();
        assert_eq!(count(&w), cells.len());
        let all: Vec<_> = cells_of(&reg, home, block).collect();
        assert!(all
            .iter()
            .all(|at| home_of(&w, &reg, *at) == Some((home, block))));
        for hit in [&all[all.len() - 1..], &all[200..900]] {
            let mut w = placed();
            for at in hit {
                w.set_block_with(*at, stone, &reg);
            }
            assert_eq!(settle(&mut w, &reg), [(home, block)]);
            assert_eq!(count(&w), hit.len(), "只剩放上去的石头");
        }
    }
}
