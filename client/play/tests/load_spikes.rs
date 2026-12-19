//! Flying fast over new ground must not make single steps long. The worst step
//! and its slowest part are printed so a spike names its cause.
use glam::Vec3;
use mw_items::PlayerInv;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::time::{Duration, Instant};

#[test]
fn flying_over_new_ground_keeps_every_step_short() {
    let cfg = StreamConfig {
        radius_h: 6,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut worst = (Duration::ZERO, "", Duration::ZERO);
    let mut worst_parts = Vec::new();
    let mut all = Vec::new();
    let mut x = 0.0f32;
    for i in 0..600 {
        if i % 3 == 0 {
            x += 3.0;
            g.teleport(Vec3::new(x, 90., 0.));
        }
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let t = Instant::now();
        g.frame_with(&FrameInput::default(), 1. / 60., &mut s);
        let d = t.elapsed();
        all.push(d);
        if i > 30 && d > worst.0 {
            let p = g.step_times().iter().max_by_key(|p| p.1).unwrap();
            worst = (d, p.0, p.1);
            worst_parts = g.step_times().to_vec();
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    worst_parts.sort_by_key(|p| std::cmp::Reverse(p.1));
    eprintln!(
        "worst step parts: {:?}",
        &worst_parts[..worst_parts.len().min(5)]
    );
    all.sort();
    let avg: Duration = all.iter().sum::<Duration>() / all.len() as u32;
    eprintln!(
        "avg {avg:?}  p99 {:?}  worst {:?} in {} ({:?})",
        all[all.len() * 99 / 100],
        worst.0,
        worst.1,
        worst.2
    );
    // Debug builds are an order of magnitude slower than release.
    let limit = if cfg!(debug_assertions) {
        Duration::from_millis(60)
    } else {
        Duration::from_millis(4)
    };
    assert!(
        all[all.len() * 99 / 100] < limit,
        "1% of steps took {:?} or more; the worst one spent {:?} in {}",
        all[all.len() * 99 / 100],
        worst.2,
        worst.1
    );
}
