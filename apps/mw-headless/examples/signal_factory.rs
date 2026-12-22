//! 信号电路同时开关上万台机器的开销：`cargo run --release -p mw-headless --example signal_factory`。
//! 机器排成一片，顶上各贴一个开关件，信号线铺满上方连成一张网，自振电路每拍翻转一次。

use mw_circuit::{Gate, Look, Piece, Site, LINK_MS, STEP_MS};
use mw_factory_host::{cover_item, CoverWant, FactoryState};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR, CHUNK_SIZE};
use std::time::Instant;

const TOP: u8 = 2;

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

fn percentile(ms: &mut [f64], p: usize) -> f64 {
    ms.sort_by(f64::total_cmp);
    ms[(ms.len() * p / 100).min(ms.len() - 1)]
}

fn measure(side: i32, wired: bool) {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut factory, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut chests = Containers::new(&reg, 64);
    let mut world = World::new();
    let chunks = side / CHUNK_SIZE + 1;
    for (x, z) in (0..chunks).flat_map(|x| (0..chunks).map(move |z| (x, z))) {
        world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
    }
    world.drain_events();
    let crusher = reg.lookup("base:crusher").unwrap();
    let cells = || (0..side).flat_map(|x| (0..side).map(move |z| (x, z)));
    let mut site = Site::new();
    for (x, z) in cells() {
        world.set_block(BlockPos::new(x, 0, z), crusher);
        if wired {
            site.edit([x, 1, z], Some(Piece::Wire(0)));
        }
    }
    let events = world.drain_events();
    factory.on_events(&world, &events, &mut chests);
    let spec = cover_item(TOP, Some(&CoverWant::Switch(1)));
    for (x, z) in cells() {
        let at = BlockPos::new(x, 0, z);
        factory.industry.configure(at, &spec).unwrap();
    }
    factory.on_events(&world, &[], &mut chests);
    if wired {
        // 反相 1 步加延时 4 步，正好一拍翻转一次。
        let gate = |g| Some(Piece::Gate(g, Look::Off, 1));
        site.edit([-1, 1, 0], gate(Gate::Inverter));
        site.edit([-2, 1, 0], gate(Gate::Delay(4)));
        for at in [
            [-3, 1, 0],
            [-3, 1, -1],
            [-2, 1, -1],
            [-1, 1, -1],
            [0, 1, -1],
        ] {
            site.edit(at, Some(Piece::Wire(0)));
        }
    }
    let start = Instant::now();
    factory.join_circuit(&mut site, 0);
    let join = start.elapsed();
    let (mut beats, mut rest, mut flips) = (Vec::new(), Vec::new(), 0);
    let mut circuit_ms = 0.0;
    for step in 1..=400u64 {
        let now = step * STEP_MS;
        let t = Instant::now();
        factory.take_circuit_links().apply(&mut site);
        let out = site.advance(now, &[]);
        factory.feed_circuit(&out.ports);
        circuit_ms += t.elapsed().as_secs_f64() * 1e3;
        flips += out.ports.len();
        factory.advance(STEP_MS).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if step <= 40 {
            continue;
        }
        if now % LINK_MS == 0 {
            beats.push(ms);
        } else {
            rest.push(ms);
        }
    }
    println!(
        "{} 台机器，接线 {wired}：对接 {join:.1?}，交换 {flips} 次，拍点中位 {:.3} ms、最高 {:.3} ms，其余步中位 {:.3} ms，电路平均 {:.3} ms",
        side * side,
        percentile(&mut beats, 50),
        percentile(&mut beats, 100),
        percentile(&mut rest, 50),
        circuit_ms / 400.0,
    );
}

fn main() {
    for side in [32, 100, 200] {
        measure(side, false);
        measure(side, true);
    }
}
