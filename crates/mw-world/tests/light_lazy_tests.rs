//! 增量光照只载入光走到的区块：编辑贴着区块边界、天光竖直接力、光传出计算范围、
//! 范围内缺区块这几类情形，都与全新世界从头泛洪的结果逐格比对。

use mw_world::*;

const STONE: BlockId = BlockId(1);
const LAMP: BlockId = BlockId(2);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        opaque: false,
        emission: 14,
        ..BlockDef::solid("base:lamp", 2)
    })
    .unwrap();
    r
}

/// 以原点区块为中心、每轴 `reach` 个区块的世界，`fill` 决定每个区块的初始方块。
fn world(reach: [i32; 3], fill: impl Fn(ChunkPos) -> Option<BlockId>) -> World {
    let mut w = World::new();
    for y in -reach[1]..=reach[1] {
        for z in -reach[2]..=reach[2] {
            for x in -reach[0]..=reach[0] {
                let pos = ChunkPos::new(coord(x), coord(y), coord(z));
                if let Some(id) = fill(pos) {
                    w.insert_chunk(pos, Chunk::filled(id));
                }
            }
        }
    }
    w
}

fn assert_matches_fresh(w: &World, reg: &Registry, ctx: &str) {
    let mut fresh = World::new();
    for pos in w.loaded() {
        fresh.insert_chunk(pos, w.chunk(pos).unwrap().clone());
    }
    FloodLight.update(&mut fresh, reg);
    for pos in w.loaded() {
        assert!(
            w.light_chunk(pos) == fresh.light_chunk(pos),
            "{ctx}：区块 {pos:?} 与从头泛洪不一致"
        );
    }
}

/// 逐个编辑，每次都更新光照并比对。
fn check_each(w: &mut World, reg: &Registry, edits: &[(BlockPos, BlockId)]) {
    FloodLight.update(w, reg);
    for &(p, id) in edits {
        w.set_block_with(p, id, reg);
        FloodLight.update(w, reg);
        assert_matches_fresh(w, reg, &format!("{p:?} 改为 {id:?}"));
    }
}

#[test]
fn lamps_on_every_corner_of_a_chunk_spread_into_its_neighbours() {
    let reg = registry();
    // 上层整块封顶，方块光与天光分开。
    let mut w = world([2, 2, 2], |p| Some(if p.y == 2 { STONE } else { AIR }));
    let mut edits = Vec::new();
    for i in 0..8 {
        let at = |bit: i32| if (i >> bit) & 1 == 0 { 0 } else { 15 };
        let p = BlockPos::new(at(0), at(1), at(2));
        edits.extend([(p, LAMP), (p, STONE), (p, LAMP)]);
    }
    let removals: Vec<_> = edits.iter().step_by(3).map(|e| (e.0, AIR)).collect();
    edits.extend(removals);
    check_each(&mut w, &reg, &edits);
}

#[test]
fn opening_and_closing_a_deep_shaft_relays_sky_light_downwards() {
    let reg = registry();
    // 最上层是天空，下面五层实心。先挖通一条竖井再封顶、重开。
    let mut w = world([1, 3, 1], |p| Some(if p.y == 3 { AIR } else { STONE }));
    FloodLight.update(&mut w, &reg);
    for y in -40..47 {
        w.set_block_with(BlockPos::new(15, y, 0), AIR, &reg);
    }
    // 井底向相邻区块开一条横道。
    for x in 16..24 {
        w.set_block_with(BlockPos::new(x, -40, 0), AIR, &reg);
    }
    let top = BlockPos::new(15, 47, 0);
    check_each(&mut w, &reg, &[(top, AIR), (top, STONE), (top, AIR)]);
    let bottom = w.light(BlockPos::new(15, -40, 0));
    assert_eq!(bottom.sky, 15, "天光要一路到底");
}

#[test]
fn light_leaving_the_region_of_one_chunk_reaches_the_next() {
    let reg = registry();
    // 水平长廊：两块编辑分别落在相距三个区块的位置，光各自越过对方范围的边界。
    let mut w = world([4, 1, 1], |p| Some(if p.y == 0 { AIR } else { STONE }));
    let mut edits = Vec::new();
    for x in [-33, -32, 31, 32, 15, 16] {
        edits.push((BlockPos::new(x, 8, 8), LAMP));
    }
    for x in [-32, 32, 16, -33, 31, 15] {
        edits.push((BlockPos::new(x, 8, 8), AIR));
    }
    check_each(&mut w, &reg, &edits);
}

#[test]
fn missing_neighbours_are_open_sky_above_and_walls_elsewhere() {
    let reg = registry();
    let mut w = world([1, 1, 1], |p| (p.x + p.y + p.z != 1).then_some(AIR));
    let mut edits = Vec::new();
    for p in [
        BlockPos::new(15, 15, 15),
        BlockPos::new(0, 15, 0),
        BlockPos::new(-1, -1, -1),
    ] {
        edits.extend([(p, STONE), (p, LAMP), (p, AIR)]);
    }
    check_each(&mut w, &reg, &edits);
}

/// 同一串编辑，每格更新一次、攒一批更新一次、全部改完再更新，光照相同；
/// 中途取走改动（会重新收拢区块）也不影响。
#[test]
fn update_frequency_and_condensing_do_not_change_the_result() {
    let reg = registry();
    let build = |batch: usize, condense: bool| {
        let mut w = world([1, 1, 1], |p| Some(if p.y < 0 { STONE } else { AIR }));
        FloodLight.update(&mut w, &reg);
        let mut seed = 0x2545_F491u32;
        for i in 0..240 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = |shift: u32, n: u32| ((seed >> shift) % n) as i32;
            let p = BlockPos::new(
                coord(at(8, 48) - 16),
                coord(at(13, 12) - 6),
                coord(at(18, 24) - 8),
            );
            let id = [STONE, AIR, LAMP][at(24, 3) as usize];
            w.set_block_with(p, id, &reg);
            if i % batch == batch - 1 {
                FloodLight.update(&mut w, &reg);
            }
            if condense && i % 7 == 0 {
                w.take_modified();
            }
        }
        FloodLight.update(&mut w, &reg);
        w
    };
    let reference = build(240, false);
    assert_matches_fresh(&reference, &reg, "整批");
    for (batch, condense) in [(1, false), (1, true), (13, true), (240, true)] {
        let other = build(batch, condense);
        for pos in reference.loaded() {
            assert!(reference.chunk(pos) == other.chunk(pos), "方块应相同");
            assert!(
                reference.light_chunk(pos) == other.light_chunk(pos),
                "每 {batch} 格更新、收拢 {condense}：区块 {pos:?} 不一致"
            );
        }
    }
}
