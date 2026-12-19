//! A world that has finished loading and stands still must cost almost nothing
//! per game step. A part of the step that scans the whole world each frame
//! shows up here by name.
use mw_items::PlayerInv;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::time::{Duration, Instant};

#[test]
fn a_settled_standing_world_costs_almost_nothing_per_step() {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut step = |g: &mut VoxelGame| {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(&FrameInput::default(), 1. / 60., &mut s)
    };
    // Load until no mesh has arrived for a while.
    let (mut quiet, deadline) = (0, Instant::now() + Duration::from_secs(120));
    while quiet < 200 && Instant::now() < deadline {
        let out = step(&mut g);
        quiet = if out.meshes.is_empty() && out.removed.is_empty() {
            quiet + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(quiet >= 200, "the world never settled");
    let mut total: std::collections::BTreeMap<&str, Duration> = Default::default();
    let began = Instant::now();
    for _ in 0..300 {
        step(&mut g);
        for (name, time) in g.step_times() {
            *total.entry(name).or_default() += *time;
        }
    }
    let per_step = began.elapsed() / 300;
    let worst = total.iter().max_by_key(|p| *p.1).unwrap();
    // Debug builds are an order of magnitude slower than release.
    let limit = if cfg!(debug_assertions) {
        Duration::from_millis(8)
    } else {
        Duration::from_millis(1)
    };
    assert!(
        per_step < limit,
        "a standing step took {per_step:?}; the slowest part is {} with {:?} per step",
        worst.0,
        *worst.1 / 300
    );
}
