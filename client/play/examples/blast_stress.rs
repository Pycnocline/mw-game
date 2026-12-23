//! 压力测量：真实单机宿主里同时引爆成千上万个炸药，看每帧耗时和各段的最长一次。
//!
//! 用法：`cargo run --release -p mw-play --example blast_stress -- 50000 [pile|field|chain]`。
//! `pile` 是埋在地下的一整堆，`field` 是铺在地面下一层、彼此相隔一格；
//! `chain` 是同样一堆但只点一个角，看连锁一路传过去。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 60.0;

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 5,
        threads: 3,
        ..StreamConfig::default()
    };
    let (profile, packs) = (WorldProfile::stable(), PackConfig::default());
    let models = Models::default();
    VoxelGame::open_with_preset(&models, None, 5, cfg, profile, packs, FLAT_PRESET).unwrap()
}

/// 一次跑到安定的记录。
struct Run {
    frames: Vec<f64>,
    /// 各段的合计与最长，毫秒。
    parts: BTreeMap<&'static str, (f64, f64)>,
    /// 最慢一帧的各段，毫秒。
    worst: Vec<(&'static str, f64)>,
    wall: Duration,
}

/// 跑到网格、光照和物理都没有欠账为止。
fn settle(g: &mut VoxelGame) -> Run {
    let (mut frames, mut parts) = (Vec::new(), BTreeMap::new());
    let (start, mut quiet) = (Instant::now(), 0);
    let (mut last, mut worst, mut top) = (start, Vec::new(), 0.0);
    while quiet < 60 && start.elapsed() < Duration::from_secs(120) {
        let t = Instant::now();
        g.frame(&FrameInput::default(), DT);
        let spent = t.elapsed();
        frames.push(ms(spent));
        if ms(spent) > top {
            top = ms(spent);
            worst = g.step_times().iter().map(|&(n, d)| (n, ms(d))).collect();
        }
        for &(name, d) in g.step_times().iter() {
            let e: &mut (f64, f64) = parts.entry(name).or_default();
            *e = (e.0 + ms(d), e.1.max(ms(d)));
        }
        let physics = g.physics_progress();
        let busy = !g.stream_is_idle()
            || g.blast_active()
            || physics.pending_fall + physics.pending_fluid > 0;
        quiet = if busy { 0 } else { quiet + 1 };
        if busy {
            last = Instant::now();
        }
        std::thread::sleep(Duration::from_secs_f32(DT).saturating_sub(spent));
    }
    Run {
        frames,
        parts,
        worst,
        wall: last - start,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let count: usize = args
        .first()
        .map_or(50_000, |a| a.parse().expect("炸药个数"));
    let field = args.get(1).is_some_and(|a| a == "field");
    let mut g = open();
    settle(&mut g);
    let charge = g.registry().lookup("base:tnt").expect("炸药已登记");
    let side = if field {
        (count as f64).sqrt().ceil() as i32
    } else {
        (count as f64).cbrt().ceil() as i32
    };
    let gap = if field { 2 } else { 1 };
    let sites: Vec<[i32; 3]> = (0..count as i32)
        .map(|i| {
            let (x, z, y) = (i % side, i / side % side, i / (side * side));
            let half = side * gap / 2;
            [x * gap - half, FLAT_SURFACE as i32 - 2 - y, z * gap - half]
        })
        .collect();
    for s in &sites {
        g.set_block(BlockPos::new(s[0], s[1], s[2]), charge);
    }
    let calm = settle(&mut g).frames;
    let base = calm[calm.len() - 30];
    let t = Instant::now();
    let chain = args.get(1).is_some_and(|a| a == "chain");
    let first = if chain { &sites[..1] } else { &sites[..] };
    let lit = g.ignite_charges(first, 50);
    println!(
        "点燃 {lit} 个，用时 {:.2} ms；平时每帧 {base:.2} ms",
        ms(t.elapsed())
    );
    let Run {
        mut frames,
        parts,
        mut worst,
        wall,
    } = settle(&mut g);
    let left = sites
        .iter()
        .filter(|s| g.block(BlockPos::new(s[0], s[1], s[2])) == Some(charge))
        .count();
    let n = frames.len();
    let slow = frames.iter().filter(|f| **f > 16.7).count();
    frames.sort_by(f64::total_cmp);
    println!(
        "没炸的 {left} 个；{:.1} 秒后全部安定；每帧 p50 {:.2} p95 {:.2} p99 {:.2} 最长 {:.2} ms；超过 16.7 ms 的 {slow}/{n} 帧",
        wall.as_secs_f64(), frames[n / 2], frames[n * 95 / 100], frames[n * 99 / 100], frames[n - 1],
    );
    worst.sort_by(|a, b| b.1.total_cmp(&a.1));
    let worst = worst.iter().take(5).map(|(n, d)| format!("{n} {d:.1}"));
    println!("  最慢一帧：{}", worst.collect::<Vec<_>>().join("，"));
    let mut rows: Vec<_> = parts.into_iter().collect();
    rows.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (name, (sum, max)) in rows.into_iter().take(9) {
        println!("  {name:14} 合计 {sum:8.1}  最长 {max:6.2} ms");
    }
}
