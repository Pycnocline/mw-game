//! 无图形的行走基准：新建世界，在出生点周围加载，再沿固定路线疾行，
//! 记录主线程每帧 `update` 耗时和缺块情况。
//! 运行：`cargo run --release -p mw-stream --example walk -- [半径] [线程数] [速度格每秒] [加载时的帧率，0 为不限] [路线: straight|roundtrip] [缓存MiB，0 为关闭]`

use mw_coord::Coord;
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{BlockPos, FaceCullMesher, Registry};
use mw_worldgen::guarantee::GuaranteePreset;
use mw_worldgen::{new_world, Palette, SpawnPreset};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn pct(v: &mut [f64], f: f64) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f64 * f) as usize]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: f64| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (radius, speed) = (arg(1, 8.) as i32, arg(3, 12.));
    let mut cfg = StreamConfig {
        radius_h: radius,
        ..StreamConfig::default()
    };
    if args.len() > 2 {
        cfg.threads = arg(2, 3.) as usize;
        cfg.max_generating = cfg.threads * 4;
    }
    let roundtrip = args.get(5).is_some_and(|v| v == "roundtrip");
    if let Some(mib) = args.get(6).and_then(|v| v.parse::<usize>().ok()) {
        cfg.clean_cache_bytes = mib.saturating_mul(1024 * 1024);
    }
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();

    let t = Instant::now();
    let w = new_world(
        1,
        palette,
        &SpawnPreset::default(),
        &GuaranteePreset::default(),
    )
    .expect("出生点");
    println!(
        "新建世界与出生点搜索：{:.0} ms，出生点 ({}, {}, {})",
        ms(t.elapsed()),
        w.spawn.x,
        w.spawn.y,
        w.spawn.z
    );
    let mut s = ChunkStreamer::new(
        Arc::new(w.gen),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg.clone(),
    );
    let start = BlockPos::new(w.spawn.x as Coord, w.spawn.y as Coord, w.spawn.z as Coord);

    // 可操作：玩家脚下 3 × 3 列都已有地面网格；视距就绪：流水线空闲。
    let pace = arg(4, 0.);
    let mut updates = 0u32;
    let (mut load_costs, mut most) = (Vec::new(), 0);
    let t = Instant::now();
    let mut playable = None;
    let mut shown = std::collections::HashSet::new();
    let c = start.chunk();
    loop {
        let begin = Instant::now();
        let u = s.update(start);
        load_costs.push(ms(begin.elapsed()));
        most = most.max(u.meshes.len());
        u.meshes.iter().for_each(|m| {
            shown.insert(m.key);
        });
        u.removed.iter().for_each(|k| {
            shown.remove(&k.map(i64::from));
        });
        let ground = (-1..=1).all(|dx| {
            (-1..=1).all(|dz| {
                (-2..=0).any(|dy| {
                    shown.contains(&[
                        i64::from(c.x + dx),
                        i64::from(c.y + dy),
                        i64::from(c.z + dz),
                    ])
                })
            })
        });
        if playable.is_none() && ground {
            playable = Some(t.elapsed());
        }
        if s.is_idle() {
            break;
        }
        updates += 1;
        let next = if pace > 0. {
            Duration::from_secs_f64(f64::from(updates) / pace)
        } else {
            t.elapsed() + Duration::from_millis(1)
        };
        std::thread::sleep(next.saturating_sub(t.elapsed()));
    }
    println!(
        "线程 {}，半径 {}×{} 区块：脚下可操作 {:.0} ms，视距就绪 {:.0} ms，{} 个区块、{} 份网格",
        cfg.threads,
        cfg.radius_h,
        cfg.radius_v,
        ms(playable.unwrap_or_default()),
        ms(t.elapsed()),
        s.stats().loaded,
        shown.len()
    );

    let t = s.timings();
    println!(
        "工作线程累计：生成 {} ms/{} 个，光照 {} ms/{} 个，网格 {} ms/{} 个",
        t.worker_ms[0],
        t.worker_jobs[0],
        t.worker_ms[1],
        t.worker_jobs[1],
        t.worker_ms[2],
        t.worker_jobs[2]
    );
    println!(
        "初次加载主线程累计：收取 {:.0} / 规划 {:.0} / 放入 {:.0} / 光照 {:.0} / 提交网格 {:.0} ms",
        ms(t.collect),
        ms(t.plan),
        ms(t.insert),
        ms(t.light),
        ms(t.meshes)
    );

    println!(
        "初次加载 update 耗时 P50 {:.2} / P95 {:.2} / P99 {:.2} / 最大 {:.2} ms，一帧最多收到 {most} 份网格",
        pct(&mut load_costs, 0.5),
        pct(&mut load_costs, 0.95),
        pct(&mut load_costs, 0.99),
        pct(&mut load_costs, 1.0)
    );

    // 沿 +x 方向疾行 20 秒（或往返各 20 秒），60 帧每秒。
    let legs = if roundtrip { 2 } else { 1 };
    let frames_per_leg = 20 * 60;
    let frames = frames_per_leg * legs;
    let mut costs = Vec::with_capacity(frames);
    let mut holes = Vec::with_capacity(frames);
    let t0 = s.timings();
    let begin = Instant::now();
    for f in 0..frames {
        let dist = if !roundtrip || f < frames_per_leg {
            speed * f as f64 / 60.0
        } else {
            let back = f - frames_per_leg;
            speed * (frames_per_leg - back) as f64 / 60.0
        };
        let x = start.x as f64 + dist;
        let eye = BlockPos::new(x as Coord, start.y, start.z);
        let t = Instant::now();
        let u = s.update(eye);
        costs.push(ms(t.elapsed()));
        u.meshes.iter().for_each(|m| {
            shown.insert(m.key);
        });
        u.removed.iter().for_each(|k| {
            shown.remove(&k.map(i64::from));
        });
        // 脚下 4 个区块半径内、地表高度附近缺少网格的列数。
        let c = eye.chunk();
        let missing = (-3..=3)
            .flat_map(|dx| (-3..=3).map(move |dz| (dx, dz)))
            .filter(|(dx, dz)| {
                (-1..=1).all(|dy| {
                    !shown.contains(&[
                        i64::from(c.x + dx),
                        i64::from(c.y + dy),
                        i64::from(c.z + dz),
                    ])
                })
            })
            .count();
        holes.push(missing as f64);
        let target = Duration::from_secs_f64((f + 1) as f64 / 60.0);
        if let Some(wait) = target.checked_sub(begin.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    let t1 = s.timings();
    let cs = s.clean_cache_stats();
    let (mut c, mut h) = (costs.clone(), holes.clone());
    let mode_label = if roundtrip {
        "往返 2×20 秒"
    } else {
        "疾行 20 秒"
    };
    println!(
        "{mode_label}（{speed} 格/秒，缓存 {} MiB）：update 耗时 P50 {:.2} / P95 {:.2} / P99 {:.2} / 最大 {:.2} ms",
        cs.budget_bytes / (1024 * 1024),
        pct(&mut c, 0.5),
        pct(&mut c, 0.95),
        pct(&mut c, 0.99),
        pct(&mut c, 1.0)
    );
    println!(
        "行走阶段重新生成：{} 个 / {} ms；缓存命中 {} / 未命中 {} / 写入 {} / 淘汰 {}，当前 {} 项 ({:.2} MiB)",
        t1.worker_jobs[0].saturating_sub(t0.worker_jobs[0]),
        t1.worker_ms[0].saturating_sub(t0.worker_ms[0]),
        cs.hits,
        cs.misses,
        cs.inserts,
        cs.evictions,
        cs.entries,
        cs.used_bytes as f64 / (1024.0 * 1024.0)
    );
    println!(
        "近处 7×7 列内缺网格的列数：P50 {:.0} / 最大 {:.0}；已加载 {}，在建 {}",
        pct(&mut h, 0.5),
        pct(&mut h, 1.0),
        s.stats().loaded,
        s.stats().generating
    );
}
