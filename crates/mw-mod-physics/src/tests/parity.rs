//! 与 `mw_world` 现行规则对照：同样的场景、同样的步数，世界结果一致。

use super::schedule::settle;
use super::*;
use crate::PhysicsState;
use mw_world::{FluidSim, Gravity, Support};

#[test]
fn water_spreads_like_the_single_player_sim() {
    let mut host = Host::new();
    let mut legacy = Host::new();
    let src = host.source();
    let mut sim = FluidSim::new();
    let mut state = PhysicsState::new();
    for p in [[0, 0, 0], [5, 0, 5]] {
        host.put(p, src);
        state.notify_changed(&host, p);
        legacy.put(p, src);
        sim.notify(&legacy.world, &legacy.reg, bp(p), 0);
    }
    // 60 个流体刻 = 3000 ms，各步之间不留变化给对方。
    for tick in 1..=60 {
        sim.step(&mut legacy.world, &legacy.reg, tick, 256);
    }
    settle(&mut host, &mut state, 3000);
    assert_eq!(state.fluid_steps(), 60);
    assert_eq!(host.snapshot(10), legacy.snapshot(10));
    assert_ne!(host.get([3, 0, 0]), air());
    assert_eq!(state.pending_fluid(), sim.pending());
}

#[test]
fn sand_and_unsupported_flower_fall_like_the_single_player_sim() {
    let mut host = Host::new();
    let mut legacy = Host::new();
    let mut grav = Gravity::new();
    let mut supp = Support::new();
    let mut state = PhysicsState::new();
    for h in [&mut host, &mut legacy] {
        let sand = h.sand;
        h.put([0, 6, 0], sand);
        h.put([0, 5, 0], sand);
        h.put([2, 3, 2], sand);
        let flower = h.flower;
        h.put([4, 0, 4], flower);
        h.put([4, -1, 4], air());
    }
    for p in [[0, 6, 0], [0, 5, 0], [2, 3, 2], [4, 0, 4], [4, -1, 4]] {
        state.notify_changed(&host, p);
        grav.notice(bp(p));
        supp.notice(bp(p));
    }
    let mut broke = Vec::new();
    let mut mine = Vec::new();
    // 12 个下落步 = 720 ms；逐格对照确保每一步都与 `mw_world::Gravity` 一致。
    for step in 1..=12u64 {
        grav.step(&mut legacy.world, &legacy.reg, 64);
        broke.extend(supp.step(&mut legacy.world, &legacy.reg, 64));
        let p = state.advance(&host, step * 60);
        host.apply(&p);
        mine.extend(p.broke);
        assert_eq!(state.fall_steps(), step);
        assert_eq!(
            host.snapshot(10),
            legacy.snapshot(10),
            "第 {step} 步世界快照一致"
        );
    }
    assert_eq!(state.fall_steps(), 12);
    assert_eq!(host.get([0, 0, 0]), host.sand);
    assert_eq!(host.get([0, 1, 0]), host.sand);
    assert_eq!(host.get([2, 0, 2]), host.sand);
    assert_eq!(host.get([4, 0, 4]), air());
    let legacy_broke: Vec<(Pos, BlockId)> = broke
        .iter()
        .map(|b: &mw_world::Broke| ([b.at.x, b.at.y, b.at.z], b.block))
        .collect();
    assert_eq!(mine, legacy_broke);
}

#[test]
fn rebuild_from_loaded_queues_falling_and_fluid_work() {
    let mut host = Host::new();
    let src = host.source();
    host.put([0, 0, 0], src);
    host.put([2, 4, 2], host.sand);
    host.put([3, 0, 3], host.flower);
    let chunks: Vec<Pos> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| [x, 0, z]))
        .collect();
    let mut state = PhysicsState::rebuild_from_loaded(5_000, &host, &chunks);
    assert_eq!(state.now_ms(), 5_000);
    assert_eq!(state.owed_fluid_ms(), 0);
    assert!(state.pending_fluid() > 0);
    assert_eq!(state.pending_gravity(), 1);
    assert_eq!(state.pending_support(), 1);
    settle(&mut host, &mut state, 8_000);
    assert_eq!(host.get([2, 0, 2]), host.sand);
    assert_ne!(host.get([1, 0, 0]), air());
}
