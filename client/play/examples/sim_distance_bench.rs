//! 模拟距离性能基准：对比桌面配置（视距 12：模拟 8 对照 12）与手机保守配置
//! （视距 6：模拟 4 对照 6）在固定种子与均匀散布生物/掉落物下的单帧模拟耗时 P50/P95/P99。

use mw_items::{ItemId, ItemStack};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use std::time::{Duration, Instant};

const SEED: i64 = 2026_2771;
const WARMUP_FRAMES: usize = 20;
const MEASURE_FRAMES: usize = 240;

fn pct(sorted: &[f64], p: f64) -> f64 {
    let idx = ((sorted.len().saturating_sub(1) as f64) * p).round() as usize;
    sorted[idx]
}

fn bench(label: &str, render: i32, sim: u32) -> (f64, f64, f64, f64) {
    let cfg = StreamConfig {
        radius_h: render,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(SEED, cfg).expect("open world");
    g.set_simulation_distance(sim);
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline
        && (!g.player().body.on_ground || g.teleporting() || !g.stream_is_idle())
    {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(2));
    }
    let p = g.player().body.pos.as_vec3();
    // 在水平视距内按区块均匀铺设生物与掉落物（每区块 1 只生物，棋盘格每两区块 1 堆掉落物）。
    for cz in -render..=render {
        for cx in -render..=render {
            let x = p.x + cx as f32 * 16.0 + 8.0;
            let z = p.z + cz as f32 * 16.0 + 8.0;
            let mm = [
                (x * 1_000.0) as i32,
                (p.y * 1_000.0) as i32,
                (z * 1_000.0) as i32,
            ];
            g.spawn_passive_actor(mm, Residency::Persistent);
            if (cx + cz).rem_euclid(2) == 0 {
                g.drop_item([x, p.y + 0.5, z], ItemStack::new(ItemId(1), 1), 64, 1.0);
            }
        }
    }
    for _ in 0..WARMUP_FRAMES {
        g.frame(&FrameInput::default(), 0.05);
    }
    let mut samples_us = Vec::with_capacity(MEASURE_FRAMES);
    for _ in 0..MEASURE_FRAMES {
        let t0 = Instant::now();
        g.frame(&FrameInput::default(), 0.05);
        samples_us.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
    }
    let mean = samples_us.iter().sum::<f64>() / samples_us.len() as f64;
    samples_us.sort_by(f64::total_cmp);
    let p50 = pct(&samples_us, 0.50);
    let p95 = pct(&samples_us, 0.95);
    let p99 = pct(&samples_us, 0.99);
    let actors = g.actor_instances(1.0).len();
    let drops = g.loose_items().count();
    println!(
        "{label}: render={render} sim={sim} actors={actors} drops={drops} mean={mean:.1}us p50={p50:.1}us p95={p95:.1}us p99={p99:.1}us"
    );
    (mean, p50, p95, p99)
}

fn main() {
    println!("seed={SEED} warmup={WARMUP_FRAMES} frames={MEASURE_FRAMES} dt=50ms");
    let d_sim = bench("desktop_sim8", 12, 8);
    let d_full = bench("desktop_sim12", 12, 12);
    let m_sim = bench("mobile_sim4", 6, 4);
    let m_full = bench("mobile_sim6", 6, 6);
    println!(
        "desktop_mean_saving={:.1}% mobile_mean_saving={:.1}%",
        (1.0 - d_sim.0 / d_full.0) * 100.0,
        (1.0 - m_sim.0 / m_full.0) * 100.0
    );
}
