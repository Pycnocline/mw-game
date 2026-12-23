//! 增量重扫的固定场景：随机操作不容易碰到、但真实可达的顺序。

use super::*;
use mw_world::{coord, WorldEvent};

/// 几棵跨区块的分叉管网：源箱、岔口和两个目标。
pub(super) fn plant_trees(site: &mut Site) {
    for (z, fork) in [(12, 8), (16, 9), (20, 0)] {
        let mut put = |x: i32, dz: i32, kind: usize| {
            let at = BlockPos::new(coord(x), 1, coord(z + dz));
            site.world.set_block(at, site.ids[kind]);
        };
        put(12, 0, 3);
        for x in 13..19 {
            put(x, 0, if x == 13 && z == 16 { 12 } else { 0 });
        }
        put(15, 0, fork);
        put(15, 1, 0);
        put(15, 2, 3);
        put(19, 0, if z == 20 { 6 } else { 3 });
    }
}

/// 只有空气的区块载入，对应单机客户端滤掉的纯地形区块。
pub(super) fn is_terrain(world: &World, event: &WorldEvent) -> bool {
    matches!(event, WorldEvent::ChunkLoaded(c)
        if world.chunk(*c).is_some_and(|ch| ch.palette().iter().all(|&b| b == AIR)))
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 1, coord(z))
}

/// 源箱在 (2,5)，主线到 (7,5) 的箱子，从 (4,5) 分出一条支路。
fn small_tree(site: &mut Site) {
    for (x, z, kind) in [(2, 5, 3), (7, 5, 3), (4, 7, 3), (4, 6, 0)] {
        site.world.set_block(at(x, z), site.ids[kind]);
    }
    for x in 3..7 {
        site.world.set_block(at(x, 5), site.ids[0]);
    }
}

fn run(site: &mut Site, full: bool, ms: u64) {
    site.flush(full);
    site.now += ms;
    site.factory.tick_to(site.now).unwrap();
}

#[test]
fn tree_beside_a_late_silent_chunk_is_built_on_the_next_rebuild() {
    let play = |full: bool| {
        let mut site = Site::new();
        site.quiet = true;
        small_tree(&mut site);
        // 树的一格贴着 x = 0 的区块边，西边的区块还没来。
        for (x, kind) in [(2, 0), (1, 0), (0, 0)] {
            site.world.set_block(at(x, 5), site.ids[kind]);
        }
        site.world.set_block(at(0, 4), site.ids[3]);
        run(&mut site, full, 50);
        assert_eq!(site.pipes.tree_count(), 0, "邻块没载入时不建");
        site.world
            .insert_chunk(ChunkPos::new(-1, 0, 0), Chunk::filled(AIR));
        run(&mut site, full, 50);
        site.world.set_block(at(28, 28), site.ids[0]);
        run(&mut site, full, 50);
        assert_eq!(site.pipes.tree_count(), 1, "下一次重建就要建起来");
        site.state()
    };
    assert_eq!(play(false), play(true));
}

#[test]
fn cutting_a_branch_keeps_the_clockwork_like_a_full_rescan() {
    let play = |full: bool| {
        let mut site = Site::new();
        small_tree(&mut site);
        site.world.set_block(at(3, 5), site.ids[12]);
        site.world.set_block(at(3, 4), site.ids[15]);
        run(&mut site, full, 50);
        assert!(site.pipes.actuate(at(3, 4), site.now), "上发条");
        run(&mut site, full, 1_000);
        site.world.set_block(at(28, 28), site.ids[0]);
        run(&mut site, full, 1_000);
        site.world.set_block(at(4, 6), AIR);
        run(&mut site, full, 1_000);
        assert_eq!((site.pipes.run_count(), site.pipes.tree_count()), (1, 0));
        site.state()
    };
    assert_eq!(play(false), play(true));
}

#[test]
fn cargo_on_a_sleeping_line_keeps_moving_on_screen() {
    let mut site = Site::new();
    for (x, kind) in [(2, 3), (3, 0), (4, 0), (5, 0), (6, 3)] {
        site.world.set_block(at(x, 5), site.ids[kind]);
    }
    run(&mut site, false, 50);
    let chest = site.chests.chest_at(&site.world, at(2, 5)).unwrap();
    let stack = Stack { item: 1, count: 1 };
    mw_logistics::store::ItemStore::give(&mut *chest.write().unwrap(), stack);
    let mut seen = Vec::new();
    for _ in 0..8 {
        run(&mut site, false, 50);
        let place = site.pipes.cargo_places(site.now).first().copied();
        seen.extend(place.map(|p| (p.cell, p.permille)));
    }
    assert!(seen.len() > 4, "{seen:?}");
    assert!(
        seen.windows(2).all(|w| w[0] < w[1]),
        "每 50 毫秒都要前进：{seen:?}"
    );
}
