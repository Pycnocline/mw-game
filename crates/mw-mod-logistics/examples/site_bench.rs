//! 现场管网的改动成本：大片管网里改一格，重建要多久。
//!
//! 用法：`site_bench [管格数] [每个场景的改动次数]`。一半物品管一半流体管，每条线 8 格，
//! 两端各一个箱子或储罐。摘要覆盖重建后又运行一段时间的在途货，用来核对两版结果相同。

use mw_logistics::Stack;
use mw_machine::{Factory, Plant};
use mw_mod_logistics::site::{Conduits, Containers, FluidPipes, Pipes};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{
    coord, BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Coord, Registry, World, AIR, CHUNK_SIZE,
};
use std::time::Instant;

const PIPE: usize = 8;
const LINE: usize = PIPE + 2;

struct Site {
    world: World,
    factory: Factory,
    conduits: Conduits,
    chests: Containers,
    pipes: Pipes,
    fluids: FluidPipes,
    lines: Vec<BlockPos>,
    ids: [BlockId; 5],
}

impl Site {
    fn new(lines: usize) -> Self {
        let mut reg = Registry::new();
        let ids = [
            "base:pipe_t0",
            "base:fluid_pipe_t0",
            "base:chest",
            "base:tank",
            "base:stone",
        ]
        .map(|name| reg.register(BlockDef::solid(name, 1)).unwrap());
        let grid = Grid::new(GridSpec {
            nodes: 0,
            links: vec![],
            sources: vec![],
            stores: vec![],
        });
        let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
        let mut world = World::new();
        // 每条线隔两格，排成一片方形，一层放不下就往上加层。
        let wide = 320 / LINE;
        let deep = 160;
        let at = |i: usize| {
            let (x, z, y) = (i % wide, i / wide % deep, i / wide / deep);
            BlockPos::new((x * (LINE + 2)) as Coord, y as Coord * 2, z as Coord * 2)
        };
        let lines: Vec<BlockPos> = (0..lines).map(at).collect();
        let far = lines
            .iter()
            .fold([0; 3], |m, p| [m[0].max(p.x), m[1].max(p.y), m[2].max(p.z)]);
        let chunks = |v: Coord| v / coord(CHUNK_SIZE) + 2;
        for x in 0..chunks(far[0]) {
            for y in 0..chunks(far[1]) {
                for z in 0..chunks(far[2]) {
                    world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
                }
            }
        }
        for (i, p) in lines.iter().enumerate() {
            let fluid = i % 2;
            for x in 0..LINE {
                let end = x == 0 || x == LINE - 1;
                let kind = if end { 2 + fluid } else { fluid };
                world.set_block(p.offset([x as i32, 0, 0]), ids[kind]);
            }
        }
        Self {
            pipes: Pipes::new(&mut factory, 4),
            fluids: FluidPipes::new(&mut factory),
            conduits: Conduits::new(&reg),
            chests: Containers::new(&reg, 64),
            world,
            factory,
            lines,
            ids,
        }
    }

    /// 处理积下的世界事件，返回毫秒数。
    fn flush(&mut self) -> f64 {
        let events = self.world.drain_events();
        self.chests.on_events(&self.world, &events);
        let t = Instant::now();
        self.pipes.note(&self.world, &self.conduits, &events);
        self.fluids.note(&self.world, &self.conduits, &events);
        let (world, factory) = (&self.world, &self.factory);
        self.pipes
            .rebuild(world, &self.conduits, factory, &mut self.chests);
        self.fluids
            .rebuild(world, &self.conduits, factory, &mut self.chests);
        t.elapsed().as_secs_f64() * 1e3
    }

    /// 卸掉一条线所在的区块再原样载回，返回两次处理的总毫秒数。
    fn reload(&mut self, at: BlockPos) -> f64 {
        let pos = at.chunk();
        let chunk = self.world.remove_chunk(pos).unwrap();
        let gone = self.flush();
        self.world.insert_chunk(pos, chunk);
        gone + self.flush()
    }

    fn fill(&mut self) {
        for (i, &p) in self.lines.iter().enumerate() {
            if i % 2 == 1 {
                let t = self.chests.tanks().tank_at(&self.world, p).unwrap();
                t.write().unwrap().fill(1, 10_000).unwrap();
            } else {
                let c = self.chests.chest_at(&self.world, p).unwrap();
                let full = Stack { item: 1, count: 64 };
                c.write().unwrap().set_slot(0, Some(full));
            }
        }
    }

    fn digest(&self) -> u64 {
        let name = |i: u32| Some(format!("n{i}"));
        let items = self.pipes.save_transit(name).unwrap();
        let fluids = self.fluids.save_transit(name).unwrap();
        items
            .iter()
            .chain(&fluids)
            .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            })
    }
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse().unwrap());
    let cells: usize = args.next().unwrap_or(100_000);
    let edits: usize = args.next().unwrap_or(20);
    let mut site = Site::new(cells / PIPE);
    let first = site.flush();
    site.fill();
    site.factory.tick_to(3_000).unwrap();
    println!(
        "cells={cells} items={} fluids={} first_ms={first:.3}",
        site.pipes.run_count(),
        site.fluids.run_count()
    );
    let mut now = 3_000;
    let stray = [0, 1, 0];
    let scenes: [(&str, [i32; 3], [usize; 2]); 4] = [
        // 远离管网的一格新管。
        ("lone_pipe", [LINE as i32, 0, 0], [0, 4]),
        // 管子上方换一块无关的方块。
        ("beside_pipe", [3, stray[1], 0], [4, 5]),
        // 剪断一条线再接回去。
        ("cut_line", [4, 0, 0], [5, 0]),
        // 换掉源箱再放回。
        ("swap_end", [0, 0, 0], [5, 2]),
    ];
    for (scene, step, kinds) in scenes {
        let mut spent: Vec<f64> = Vec::new();
        for n in 0..edits {
            // 只动物品线，均匀散在整片里。
            let line = site.lines[(n / 2 * 7_919 * 2) % (site.lines.len() / 2 * 2)];
            let kind = kinds[n % 2];
            let block = if kind == 5 { AIR } else { site.ids[kind] };
            site.world.set_block(line.offset(step), block);
            spent.push(site.flush());
            now += 50;
            site.factory.tick_to(now).unwrap();
        }
        spent.sort_by(f64::total_cmp);
        let mean = spent.iter().sum::<f64>() / spent.len() as f64;
        println!(
            "scene={scene} edits={edits} mean_ms={mean:.4} p50_ms={:.4} max_ms={:.4} digest={:016x}",
            spent[spent.len() / 2],
            spent[spent.len() - 1],
            site.digest()
        );
    }
    let mut spent: Vec<f64> = (0..edits)
        .map(|n| site.reload(site.lines[n * 7_919 % site.lines.len()]))
        .collect();
    spent.sort_by(f64::total_cmp);
    println!(
        "scene=reload_chunk edits={edits} p50_ms={:.4} max_ms={:.4} digest={:016x}",
        spent[spent.len() / 2],
        spent[spent.len() - 1],
        site.digest()
    );
}
