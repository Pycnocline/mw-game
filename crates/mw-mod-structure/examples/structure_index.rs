//! 多方块空间索引的规模曲线：固定布局的窑体，分别测单次编辑、单个区块加载、整份读档与伸缩蓝图检查。
//!
//! 只用 `StructureSite`、`StructureSystem` 与 `check` 的公开接口，换到旧提交上也能原样编译，便于前后对比。
//! 布局与编辑序列全部写死，不含随机数；`检查次数` 与机器快慢无关，是主信号，耗时作辅助。
//!
//! cargo run --release --locked -p mw-mod-structure --example structure_index -- [规模,…] [加载上限] [读档上限] [阵列上限]
#![deny(missing_docs, unsafe_code)]

use mw_mod_structure::{
    kiln_blueprint_json, kiln_bricks, StructureModule, StructureSite, KILN_BLOCKS,
};
use mw_runtime::System;
use mw_structure::array_blueprint::{
    array_block_names, array_blueprint_json, ARRAY_CONTROLLER, ARRAY_SHELLS,
};
use mw_structure::{check, Blueprint};
use mw_world::{
    coord, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Registry, World, WorldEvent,
};
use std::collections::BTreeSet;
use std::hint::black_box;
use std::time::Instant;

/// 相邻窑体的间距：每个区块 8 台，互不重叠。
const PITCH: i32 = 8;
/// 单项采样的时间预算（毫秒）与最少采样数，超慢的旧实现也能收尾。
const BUDGET_MS: u128 = 3_000;
const MIN_SAMPLES: usize = 3;

struct Rig {
    world: World,
    reg: Registry,
    site: StructureSite,
    controllers: Vec<BlockPos>,
    setup_ms: f64,
}

/// 第 `i` 台控制器的位置：铺成两层高的方阵。
fn place(i: usize, n: usize) -> BlockPos {
    let side = ((n as f64 / 2.0).sqrt().ceil() as usize).max(1);
    let (x, z, y) = (i / 2 % side, i / 2 / side, i % 2);
    BlockPos::new(
        coord(x as i32 * PITCH + 2),
        coord(y as i32 * PITCH + 2),
        coord(z as i32 * PITCH + 2),
    )
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    for name in KILN_BLOCKS {
        reg.register(BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

/// 一台成形窑体的全部方块。
fn kiln(at: BlockPos) -> Vec<(BlockPos, &'static str)> {
    let [ctrl, brick, port] = KILN_BLOCKS;
    let mut out = vec![(at, ctrl), (at.offset([-1, 0, 0]), port)];
    out.extend(kiln_bricks().into_iter().map(|d| (at.offset(d), brick)));
    out
}

fn rig(n: usize) -> Rig {
    let reg = registry();
    let id = |name: &str| reg.lookup(name).unwrap();
    let controllers: Vec<BlockPos> = (0..n).map(|i| place(i, n)).collect();
    let mut world = World::new();
    let cells: Vec<_> = controllers.iter().flat_map(|&c| kiln(c)).collect();
    let mut chunks: BTreeSet<_> = cells.iter().map(|c| c.0.chunk()).collect();
    chunks.extend(cells.iter().map(|c| c.0.offset([0, 3, 0]).chunk()));
    for c in chunks {
        world.insert_chunk(c, Chunk::filled(mw_world::AIR));
    }
    for (pos, name) in cells {
        world.set_block(pos, id(name));
    }
    world.drain_events();
    let mut site = StructureSite::new(&reg, &[&kiln_blueprint_json()]).unwrap();
    // 只报控制器：旧实现按整区块加载建场景是平方乃至立方的，十万台建不起来。
    let ctrl = id(KILN_BLOCKS[0]);
    let events: Vec<_> = controllers
        .iter()
        .map(|&pos| changed(pos, mw_world::AIR, ctrl))
        .collect();
    let start = Instant::now();
    site.apply(&world, &events);
    let setup_ms = start.elapsed().as_secs_f64() * 1e3;
    assert_eq!(site.snapshot().formed, n, "全部窑体应成形");
    Rig {
        world,
        reg,
        site,
        controllers,
        setup_ms,
    }
}

fn changed(pos: BlockPos, old: BlockId, new: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged { pos, old, new }
}

/// 预热一成后逐次计时，报告中位数、P99 与每次的结构检查次数。
fn sample(name: &str, n: usize, most: usize, mut step: impl FnMut(usize) -> u64) {
    for i in 0..(most / 10).max(1) {
        step(i);
    }
    let begin = Instant::now();
    let (mut ns, mut checks) = (Vec::new(), 0);
    while ns.len() < most && (ns.len() < MIN_SAMPLES || begin.elapsed().as_millis() < BUDGET_MS) {
        let i = ns.len();
        let start = Instant::now();
        checks += step(i);
        ns.push(start.elapsed().as_nanos() as f64 / 1e3);
    }
    ns.sort_by(f64::total_cmp);
    let at = |q: f64| ns[((ns.len() - 1) as f64 * q).round() as usize];
    println!(
        "{name:<14} n={n:<7} 中位 {:>12.2} us  P99 {:>12.2} us  检查/次 {:>9.1}  采样 {}",
        at(0.5),
        at(0.99),
        checks as f64 / ns.len() as f64,
        ns.len()
    );
}

/// 单次编辑：`near` 为真时拆装一块窑砖，否则在结构够不到的角落放一块。
fn edit(r: &mut Rig, near: bool) {
    let n = r.controllers.len();
    let brick = r.reg.lookup(KILN_BLOCKS[1]).unwrap();
    let name = if near { "编辑窑砖" } else { "编辑空地" };
    sample(name, n, 1_000, |i| {
        // 每两步拆装同一格，走遍不同的窑体。
        let c = r.controllers[(i / 2).wrapping_mul(7_919) % n];
        let pos = c.offset(if near { [1, 1, 0] } else { [4, 4, 4] });
        let (old, new) = match (near, i % 2 == 0) {
            (true, true) | (false, false) => (brick, mw_world::AIR),
            _ => (mw_world::AIR, brick),
        };
        r.world.set_block(pos, new);
        let before = r.site.checks_run();
        r.site.apply(&r.world, &[changed(pos, old, new)]);
        r.site.checks_run() - before
    });
}

fn load(r: &mut Rig) {
    let n = r.controllers.len();
    sample("加载区块", n, 200, |i| {
        let chunk = r.controllers[i.wrapping_mul(7_919) % n].chunk();
        let before = r.site.checks_run();
        r.site.apply(&r.world, &[WorldEvent::ChunkLoaded(chunk)]);
        r.site.checks_run() - before
    });
}

fn restore(n: usize) {
    let module = StructureModule::new(
        vec![kiln_blueprint_json()],
        KILN_BLOCKS.map(str::to_owned).to_vec(),
        vec![],
    );
    let system = module.create_system().unwrap();
    let mut cells: Vec<_> = (0..n).flat_map(|i| kiln(place(i, n))).collect();
    cells.sort();
    let mut w = mw_runtime::Writer::new();
    w.u8(0).u32(cells.len() as u32);
    for (p, name) in &cells {
        w.pos(*p).str(name);
    }
    let bytes = w.finish();
    sample("整份读档", n, 5, |_| {
        let next = system.restore(system.version(), &bytes).unwrap();
        assert_eq!(next.save(), bytes, "读档后再存应逐字节相同");
        black_box(&next).snapshot().checks_run
    });
}

/// 伸缩蓝图缺一块时的单次检查：旧实现会为每个丢弃的长度克隆并排序问题清单。
fn telescope() {
    let reg = registry();
    let bp = Blueprint::from_json(
        r#"{"id":"base:long","controllers":["base:kiln_ctrl"],"cells":[],
        "telescope":{"step":[0,0,1],"min":3,"max":16,
        "cells":[{"at":[0,0,1],"blocks":["base:kiln_brick"]},{"at":[1,0,1],"blocks":["base:kiln_brick"]},
                 {"at":[-1,0,1],"blocks":["base:kiln_brick"]},{"at":[0,1,1],"blocks":["base:kiln_brick"]}],
        "tail":[{"at":[0,0,1],"blocks":["base:kiln_port"]}]}}"#,
        &reg,
    )
    .unwrap();
    let mut world = World::new();
    for cz in 0..2 {
        world.insert_chunk(
            mw_world::ChunkPos::new(0, 0, cz),
            Chunk::filled(mw_world::AIR),
        );
    }
    let at = BlockPos::new(8, 8, 8);
    world.set_block(at, reg.lookup(KILN_BLOCKS[0]).unwrap());
    sample("伸缩检查", 1, 5_000, |_| {
        black_box(check(&bp, at, &world));
        1
    });
}

/// 常驻内存（MiB），只在 Linux 上有；别的平台报 0。
fn rss_mib() -> f64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split(' ').nth(1)?.parse::<f64>().ok())
        .map_or(0.0, |pages| pages * 4_096.0 / 1_048_576.0)
}

/// 最长的真实蓝图：储能阵列能伸 64 节。只放控制器，不成形，每次检查都要试遍全部长度。
fn arrays(n: usize) {
    let mut reg = Registry::new();
    for name in array_block_names() {
        reg.register(BlockDef::solid(&name, 0)).unwrap();
    }
    let id = |name: &str| reg.lookup(name).unwrap();
    let (ctrl, shell) = (id(ARRAY_CONTROLLER), id(ARRAY_SHELLS[0]));
    let at = |i: usize| {
        let p = place(i, n);
        BlockPos::new(p.x * 2, p.y * 2, p.z * 2)
    };
    let mut world = World::new();
    let mut events = Vec::new();
    for i in 0..n {
        world.insert_chunk(at(i).chunk(), Chunk::filled(mw_world::AIR));
        world.set_block(at(i), ctrl);
        events.push(changed(at(i), mw_world::AIR, ctrl));
    }
    world.drain_events();
    let mut site = StructureSite::new(&reg, &[&array_blueprint_json()]).unwrap();
    let (start, before) = (Instant::now(), rss_mib());
    site.apply(&world, &events);
    println!(
        "建储能阵列 n={n}：登记 {:.1} ms，常驻内存增加 {:.1} MiB",
        start.elapsed().as_secs_f64() * 1e3,
        rss_mib() - before
    );
    sample("阵列旁编辑", n, 200, |i| {
        let pos = at((i / 2).wrapping_mul(7_919) % n).offset([0, 1, 0]);
        let (old, new) = if i % 2 == 0 {
            (mw_world::AIR, shell)
        } else {
            (shell, mw_world::AIR)
        };
        world.set_block(pos, new);
        let before = site.checks_run();
        site.apply(&world, &[changed(pos, old, new)]);
        site.checks_run() - before
    });
    sample("阵列区块", n, 200, |i| {
        let chunk = at(i.wrapping_mul(7_919) % n).chunk();
        let before = site.checks_run();
        site.apply(&world, &[WorldEvent::ChunkLoaded(chunk)]);
        site.checks_run() - before
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cap = |i: usize| -> usize {
        args.get(i)
            .map_or(usize::MAX, |s| s.parse().expect("上限须为整数"))
    };
    let sizes = args.first().map_or("1000,10000,100000", String::as_str);
    telescope();
    for n in sizes.split(',').map(|s| s.parse().expect("规模须为整数")) {
        if n <= cap(3) {
            arrays(n);
        }
        let mut r = rig(n);
        println!("建场景 n={n}：登记控制器 {:.1} ms", r.setup_ms);
        edit(&mut r, false);
        edit(&mut r, true);
        if n <= cap(1) {
            load(&mut r);
        }
        if n <= cap(2) {
            restore(n);
        }
    }
}
