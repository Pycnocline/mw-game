//! `FallMode::Bodies` 移交接口测试：连通簇判定、去重、兜底回退、碎裂与存档不变性。

use super::schedule::settle;
use super::*;
use crate::{decode_v1, encode_v1, FallMode, PhysicsState, FALL_STEP_MS};
use mw_world::coord;

#[test]
fn default_mode_is_grid_and_matches_step_by_step_fall() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    assert_eq!(state.fall_mode(), FallMode::Grid);
    host.put([0, 4, 0], host.sand);
    state.notify_changed(&host, [0, 4, 0]);
    let p = state.advance(&host, FALL_STEP_MS);
    host.apply(&p);
    assert!(p.loose.is_empty());
    assert_eq!(host.get([0, 3, 0]), host.sand);
    assert_eq!(host.get([0, 4, 0]), air());
}

#[test]
fn bodies_mode_reports_floating_cluster_without_modifying_cells_or_repeating() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    let cells = [[2, 5, 2], [2, 6, 2], [2, 7, 2], [3, 6, 2]];
    for p in cells {
        host.put(p, host.sand);
    }
    for p in cells {
        state.notify_changed(&host, p);
    }

    let p1 = state.advance(&host, FALL_STEP_MS);
    // 物理不改格子，也不产生碎裂；整个 6 邻接连通簇一次上报。
    assert!(p1.sets.is_empty());
    assert!(p1.broke.is_empty());
    let mut expected: Vec<(Pos, BlockId)> = cells.into_iter().map(|p| (p, host.sand)).collect();
    expected.sort_unstable_by_key(|&(p, _)| p);
    assert_eq!(p1.loose, vec![expected]);
    for p in cells {
        assert_eq!(host.get(p), host.sand);
    }

    // 宿主尚未移走时，再次推进或重新通知都不会重复上报。
    for p in cells {
        state.notify_changed(&host, p);
    }
    let p2 = state.advance(&host, 3 * FALL_STEP_MS);
    assert!(p2.sets.is_empty());
    assert!(p2.loose.is_empty());

    // 宿主移走成空气并通知后，已移交集合被清理，同位置再放沙可重新上报。
    for p in cells {
        host.put(p, air());
        state.notify_changed(&host, p);
    }
    host.put([2, 5, 2], host.sand);
    state.notify_changed(&host, [2, 5, 2]);
    let p3 = state.advance(&host, 4 * FALL_STEP_MS);
    assert_eq!(p3.loose, vec![vec![([2, 5, 2], host.sand)]]);
}

#[test]
fn bodies_mode_does_not_hand_off_cluster_with_any_support() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    // 左侧沙落在石头 (0, 0, 0) 上，右侧两格悬空，但整簇与左侧相连。
    host.put([0, 0, 0], STONE);
    let sand = [[0, 1, 0], [1, 1, 0], [2, 1, 0]];
    for p in sand {
        host.put(p, host.sand);
    }
    for p in sand {
        state.notify_changed(&host, p);
    }
    let p1 = state.advance(&host, FALL_STEP_MS);
    assert!(p1.loose.is_empty());
    assert!(p1.sets.is_empty());

    // 挖掉唯一支撑后整簇一起移交。
    host.put([0, 0, 0], air());
    state.notify_changed(&host, [0, 0, 0]);
    let p2 = state.advance(&host, 2 * FALL_STEP_MS);
    let mut expected: Vec<(Pos, BlockId)> = sand.into_iter().map(|p| (p, host.sand)).collect();
    expected.sort_unstable_by_key(|&(p, _)| p);
    assert_eq!(p2.loose, vec![expected]);
}

#[test]
fn bodies_mode_hands_off_sand_above_water_without_modifying_water() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    let src = host.source();
    host.put([1, 0, 1], src);
    host.put([1, 2, 1], host.sand);
    state.notify_changed(&host, [1, 2, 1]);
    let p = state.advance(&host, FALL_STEP_MS);
    assert_eq!(p.loose, vec![vec![([1, 2, 1], host.sand)]]);
    assert!(p.sets.is_empty());
    assert_eq!(host.get([1, 0, 1]), src);
    assert_eq!(host.get([1, 2, 1]), host.sand);
}

#[test]
fn fall_in_grid_switches_failed_cluster_to_grid_fallback_without_rehanding_off() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    let col = [[2, 3, 2], [2, 4, 2], [2, 5, 2]];
    for p in col {
        host.put(p, host.sand);
        state.notify_changed(&host, p);
    }

    let p1 = state.advance(&host, FALL_STEP_MS);
    assert_eq!(p1.loose.len(), 1);
    let failed: Vec<Pos> = p1.loose[0].iter().map(|&(p, _)| p).collect();
    state.fall_in_grid(&failed);

    // 第 2..=4 步逐格落到底，期间不再重复上报到 `loose`。
    for step in 1..=3i32 {
        let p = state.advance(&host, (step as u64 + 1) * FALL_STEP_MS);
        host.apply(&p);
        assert!(p.loose.is_empty(), "兜底期间不重复上报");
        for y in (3 - step)..=(5 - step) {
            assert_eq!(
                host.get([2, coord(y), 2]),
                host.sand,
                "第 {step} 步 y = {y}"
            );
        }
        assert_eq!(host.get([2, coord(6 - step), 2]), air());
    }
    settle(&mut host, &mut state, 10 * FALL_STEP_MS);
    for y in 0..=2 {
        assert_eq!(host.get([2, y, 2]), host.sand);
    }
    assert_eq!(state.pending_gravity(), 0);
}

#[test]
fn bodies_mode_still_breaks_sand_on_non_full_block() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    host.put([3, 0, 3], host.flower);
    host.put([3, 1, 3], host.sand);
    state.notify_changed(&host, [3, 0, 3]);
    state.notify_changed(&host, [3, 1, 3]);

    let p = state.advance(&host, FALL_STEP_MS);
    assert!(p.loose.is_empty());
    assert_eq!(p.broke, vec![([3, 1, 3], host.sand)]);
    host.apply(&p);
    assert_eq!(host.get([3, 1, 3]), air());
    assert_eq!(host.get([3, 0, 3]), host.flower);
}

#[test]
fn mode_and_handoff_state_do_not_change_save_format() {
    let mut host = Host::new();
    let mut grid = PhysicsState::new();
    let mut bodies = PhysicsState::new();
    bodies.set_fall_mode(FallMode::Bodies);
    host.put([0, 4, 0], host.sand);
    grid.notify_changed(&host, [0, 4, 0]);
    bodies.notify_changed(&host, [0, 4, 0]);
    assert_eq!(encode_v1(&grid), encode_v1(&bodies));

    // 即使 `bodies` 中存在已移交记录，存档编码字节布局与 v1 完全一致，读档后默认回到 `Grid`。
    let _ = bodies.advance(&host, FALL_STEP_MS);
    let bytes = encode_v1(&bodies);
    let restored = decode_v1(&bytes).unwrap();
    assert_eq!(restored.fall_mode(), FallMode::Grid);
    assert_eq!(encode_v1(&restored), bytes);
}

#[test]
fn switching_back_to_grid_requeues_handed_cells() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.set_fall_mode(FallMode::Bodies);
    host.put([0, 3, 0], host.sand);
    state.notify_changed(&host, [0, 3, 0]);
    let p1 = state.advance(&host, FALL_STEP_MS);
    assert_eq!(p1.loose.len(), 1);
    assert_eq!(host.get([0, 3, 0]), host.sand);

    state.set_fall_mode(FallMode::Grid);
    let p2 = state.advance(&host, 2 * FALL_STEP_MS);
    host.apply(&p2);
    assert!(p2.loose.is_empty());
    assert_eq!(host.get([0, 2, 0]), host.sand);
}
