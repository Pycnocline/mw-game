//! 空闲管网一帧的推进成本：没有货、源箱也空的大片管网。
//!
//! 用法：`idle_bench [管格数] [帧数]`。直链每条 8 格；分叉网每张 8 格，一个源箱、两个目标箱。
//! 每帧 50 毫秒游戏时间。`busy` 是有货的源箱所占百分比，看忙的线会不会拖上闲的。
//! `bytes_per_cell` 是建好管网后，管网部分新占的内存除以管格数，不含方块和箱子。

use mw_logistics::Stack;
use mw_machine::{Factory, Plant};
use mw_mod_logistics::site::{Conduits, Containers, Pipes};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{
    coord, BlockDef, BlockPos, Chunk, ChunkPos, Coord, Registry, World, AIR, CHUNK_SIZE,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const PIPE: usize = 8;

/// 记下还没释放的字节数。
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: 原样转交系统分配器，只多记一个数。
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

struct Site {
    world: World,
    factory: Factory,
    chests: Containers,
    pipes: Pipes,
    sources: Vec<BlockPos>,
    bytes: usize,
}

fn build(nets: usize, forked: bool) -> Site {
    let mut reg = Registry::new();
    let [pipe, chest] =
        ["base:pipe_t0", "base:chest"].map(|name| reg.register(BlockDef::solid(name, 1)).unwrap());
    let grid = Grid::new(GridSpec {
        nodes: 0,
        links: vec![],
        sources: vec![],
        stores: vec![],
    });
    let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
    let mut world = World::new();
    let (wide, deep) = (27, 100);
    let at = |i: usize| {
        let (x, z, y) = (i % wide, i / wide % deep, i / wide / deep);
        BlockPos::new(x as Coord * 12 + 2, y as Coord * 2 + 2, z as Coord * 4 + 2)
    };
    let sources: Vec<BlockPos> = (0..nets).map(at).collect();
    let far = at(nets.max(wide * deep) - 1);
    let chunks = |v: Coord| (v + 14) / coord(CHUNK_SIZE) + 2;
    for x in 0..chunks(wide as Coord * 12) {
        for y in 0..chunks(far.y) {
            for z in 0..chunks(deep as Coord * 4) {
                world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
    }
    for p in &sources {
        world.set_block(*p, chest);
        let last = if forked { PIPE as i32 - 1 } else { PIPE as i32 };
        for x in 1..=last {
            world.set_block(p.offset([x, 0, 0]), pipe);
        }
        world.set_block(p.offset([last + 1, 0, 0]), chest);
        if forked {
            world.set_block(p.offset([4, 0, 1]), pipe);
            world.set_block(p.offset([4, 0, 2]), chest);
        }
    }
    let mut pipes = Pipes::new(&mut factory, 4);
    let conduits = Conduits::new(&reg);
    let mut chests = Containers::new(&reg, 64);
    let events = world.drain_events();
    chests.on_events(&world, &events);
    // 先让箱子建好，别算到管网头上。
    for p in world_chests(&sources, forked) {
        chests.chest_at(&world, p);
    }
    let before = LIVE.load(Ordering::Relaxed);
    pipes.note(&world, &conduits, &events);
    pipes.rebuild(&world, &conduits, &factory, &mut chests);
    let bytes = LIVE.load(Ordering::Relaxed) - before;
    Site {
        world,
        factory,
        chests,
        pipes,
        sources,
        bytes,
    }
}

fn world_chests(sources: &[BlockPos], forked: bool) -> Vec<BlockPos> {
    let far = PIPE as i32 + i32::from(!forked);
    let side = forked.then_some([4, 0, 2]);
    let ends = [Some([0; 3]), Some([far, 0, 0]), side];
    let around = |p: &BlockPos| {
        ends.into_iter()
            .flatten()
            .map(|d| p.offset(d))
            .collect::<Vec<_>>()
    };
    sources.iter().flat_map(around).collect()
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse().unwrap());
    let cells: usize = args.next().unwrap_or(100_000);
    let frames: usize = args.next().unwrap_or(200);
    for forked in [false, true] {
        let mut site = build(cells / PIPE, forked);
        let mut now = 0;
        for busy in [0, 1, 100] {
            if busy > 0 {
                for &p in site.sources.iter().step_by(100 / busy) {
                    let c = site.chests.chest_at(&site.world, p).unwrap();
                    let full = Stack { item: 1, count: 64 };
                    c.write().unwrap().set_slot(0, Some(full));
                }
            }
            let mut spent: Vec<f64> = (0..frames)
                .map(|_| {
                    now += 50;
                    let t = Instant::now();
                    site.factory.tick_to(now).unwrap();
                    t.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            spent.sort_by(f64::total_cmp);
            let name = |i| Some(format!("n{i}"));
            let mut bytes = site.pipes.save_transit(name).unwrap();
            bytes.extend(site.pipes.save_trees(name).unwrap());
            let digest = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            });
            println!(
                "cells={cells} forked={forked} busy={busy} lines={} trees={} bytes_per_cell={:.0} mean_ms={:.4} p50_ms={:.4} max_ms={:.4} digest={digest:016x}",
                site.pipes.run_count(),
                site.pipes.tree_count(),
                site.bytes as f64 / cells as f64,
                spent.iter().sum::<f64>() / spent.len() as f64,
                spent[spent.len() / 2],
                spent[spent.len() - 1],
            );
        }
    }
}
