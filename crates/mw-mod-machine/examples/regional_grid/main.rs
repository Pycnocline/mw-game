//! cargo run --locked --release -p mw-mod-machine --example regional_grid
//! 默认五种拓扑 × 全量/增量 × 1/2/4/8 线程，预热 60 帧，计时 300 帧。
//! --threads 8 --topology rewire --read delta --warmup 60 --frames 300 --audit-frames
//! --hz 20、60（默认）或 120。供电按游戏时间变化，拆接电缆仍按帧触发。
//! 增量读取默认在发布时计算（--projection eager），--projection lazy 改为查询时计算。
//! 默认每帧顺序轮查一台。--queries 1 到 99999 按编号分散查询，100000 并行展开镜像。
//! CSV 列保持不变，updated_rows 统计发布的行数，频率、查询量和投影方式由命令记录。
mod audit;
mod world;
use mw_machine::{ProductionCursor, ProductionMirror};
use mw_mod_machine::Workshop;
use mw_runtime::SimPool;
use std::{hint::black_box, time::Instant};
use world::{World, CASES, COUNT};

fn option(name: &str) -> Option<String> {
    let mut args = std::env::args();
    args.find(|s| s == name)
        .map(|_| args.next().expect("缺少参数"))
}

fn subscription(read: &str) -> (ProductionCursor, Option<usize>) {
    if read == "full" {
        return (ProductionCursor::default(), None);
    }
    let cursor = match option("--projection").as_deref() {
        None | Some("eager") => ProductionCursor::default(),
        Some("lazy") => ProductionCursor::deferred(),
        _ => panic!("--projection 只接受 eager 或 lazy"),
    };
    let queries = option("--queries").map(|s| {
        let n = s.parse::<usize>().expect("--queries 需要正整数");
        assert!((1..=COUNT).contains(&n), "--queries 范围为 1 到 {COUNT}");
        n
    });
    (cursor, queries)
}

fn run(
    case: &str,
    read: &str,
    threads: usize,
    hz: u64,
    warmup: u64,
    frames: u64,
    audit_frames: bool,
) -> u64 {
    let (mut cursor, queries) = subscription(read);
    let pool = (threads > 1).then(|| SimPool::new(threads).unwrap());
    let pool = pool.as_ref();
    let pages = Workshop::production_pages(pool);
    let build = Instant::now();
    let mut w = World::build(case);
    let build_ms = build.elapsed().as_secs_f64() * 1000.;
    let mut mirror = ProductionMirror::default();
    let mut rows = Vec::new();
    let mut times = Vec::with_capacity(frames as usize);
    let mut hash = 0xcbf29ce484222325;
    let mut cold = 0;
    let stages = std::env::args().any(|s| s == "--stages");
    let mut sim = 0;
    let (mut changed, mut touched, mut edits) = (0, 0, 0);
    for frame in 0..warmup + frames {
        let start = Instant::now();
        w.step(frame, hz, pool);
        let advanced = if stages {
            start.elapsed().as_nanos() as u64
        } else {
            0
        };
        let plant = &w.shop.factory.plant;
        let updates = if read == "full" {
            w.shop.read_production_into(1, w.output, pool, &mut rows);
            black_box(&rows);
            rows.len()
        } else {
            let delta = cursor.read(plant, 1, w.output, &pages);
            let n = delta.changed_rows();
            assert!(mirror.apply(delta));
            match queries {
                None => {
                    black_box(mirror.row(frame as usize % COUNT).unwrap());
                }
                Some(COUNT) => {
                    mirror.materialize(&pages, &mut rows);
                    black_box(&rows);
                }
                Some(count) => {
                    // 步长与机器总数互质，同帧内不重复。逐帧更换起点。
                    for j in 0..count {
                        let id = (frame as usize * 997 + j * 7919) % COUNT;
                        black_box(mirror.row(id).unwrap());
                    }
                }
            }
            n
        };
        let nanos = start.elapsed().as_nanos() as u64;
        let stats = plant.district_stats().expect("未走分区路径");
        if frame == 0 {
            cold = nanos;
        }
        if w.edit && frame > 0 {
            assert!(stats.rewired);
        }
        if frame >= warmup {
            sim += advanced;
            times.push(nanos);
            changed += updates;
            touched += stats.touched;
            edits += usize::from(stats.rewired);
        }
        let last = frame + 1 == frames + warmup;
        if audit_frames || (frame + 1) % hz == 0 || last {
            audit::check(
                &w,
                pool,
                &mut rows,
                (read == "delta").then_some(&mirror),
                &mut hash,
                last,
            );
        }
    }
    times.sort_unstable();
    let avg = times.iter().sum::<u64>() as f64 / frames as f64;
    let p99 = times[(times.len() * 99).div_ceil(100) - 1];
    let max = times.last().unwrap();
    let regions = w.shop.factory.plant.district_stats().unwrap().regions;
    let delivered = w.cargo.as_ref().map_or(0, |f| f.delivered());
    let in_transit = w.cargo.as_ref().map_or(0, |f| f.in_transit());
    let sim_ns = if stages {
        format!("{:.2}", sim as f64 / frames as f64)
    } else {
        String::new()
    };
    println!("{case},{read},{threads},{warmup},{frames},{avg:.2},{p99},{max},{build_ms:.3},{cold},{regions},{touched},{edits},{changed},{delivered},{in_transit},{hash:016x},{sim_ns}");
    hash
}

fn main() {
    let hz = option("--hz").map_or(60, |s| s.parse::<u64>().unwrap());
    assert!(matches!(hz, 20 | 60 | 120), "--hz 只接受 20、60 或 120");
    let warmup = option("--warmup").map_or(60, |s| s.parse().unwrap());
    let frames = option("--frames").map_or(300, |s| s.parse().unwrap());
    // 所有频率沿用原有游戏时长上限，确保库存足以覆盖整个样本。
    let limit = 2600 * hz / 60;
    assert!(frames > 0 && warmup < limit && frames <= limit - warmup);
    let audit = std::env::args().any(|s| s == "--audit-frames");
    let cases = option("--topology");
    let reads = option("--read");
    let threads = option("--threads").map_or_else(
        || vec![1, 2, 4, 8],
        |s| s.split(',').map(|n| n.parse::<usize>().unwrap()).collect(),
    );
    assert!(threads.iter().all(|t| *t > 0));
    assert!(cases.as_ref().is_none_or(|s| CASES.contains(&s.as_str())));
    assert!(reads
        .as_ref()
        .is_none_or(|s| ["full", "delta"].contains(&s.as_str())));
    println!("case,read,threads,warmup,frames,avg_ns,p99_ns,max_ns,build_ms,cold_ns,regions,touched,rewires,updated_rows,delivered,in_transit,hash,sim_ns");
    for case in CASES {
        if cases.as_ref().is_some_and(|s| s != case) {
            continue;
        }
        let mut reference = None;
        for read in ["full", "delta"] {
            if reads.as_ref().is_some_and(|s| s != read) {
                continue;
            }
            for &n in &threads {
                let hash = run(case, read, n, hz, warmup, frames, audit);
                assert_eq!(hash, *reference.get_or_insert(hash));
            }
        }
    }
}
