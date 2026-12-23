//! 模拟距离冻结与恢复：范围外流体/下落/支撑待查项保留在队列中，重新进入后继续按游戏时间推进。

use super::*;
use crate::PhysicsState;
use std::collections::BTreeSet;

#[test]
fn frozen_chunk_preserves_fluid_gravity_and_support_queues_and_resumes() {
    let mut host = Host::new();
    let water_pos = [0, 0, 0];
    let sand_pos = [4, 2, 0];
    let flower_pos = [8, 1, 0];
    host.put(water_pos, host.source());
    host.put(sand_pos, host.sand);
    host.put([8, 0, 0], STONE);
    host.put(flower_pos, host.flower);
    host.put([8, 0, 0], air());

    let mut state = PhysicsState::at(0);
    state.notify_changed_many(&host, &[water_pos, sand_pos, [8, 0, 0], flower_pos]);
    let before_fluid = state.pending_fluid();
    let before_grav = state.pending_gravity();
    let before_sup = state.pending_support();
    assert!(before_fluid > 0 && before_grav > 0 && before_sup > 0);

    // 仅激活远离目标的区块 [1, 0, 0]：目标区块 [0, 0, 0] 的待查项不得被丢弃或结算。
    let away = BTreeSet::from([[1, 0, 0]]);
    for step in 1..=10 {
        let p = state.advance_in(&host, step * 100, Some(&away));
        assert!(p.sets.is_empty(), "冻结区块不得产出写入");
        assert!(p.broke.is_empty());
    }
    assert_eq!(state.pending_fluid(), before_fluid);
    assert_eq!(state.pending_gravity(), before_grav);
    assert_eq!(state.pending_support(), before_sup);
    assert_eq!(host.get(sand_pos), host.sand);
    assert_eq!(host.get(flower_pos), host.flower);

    // 目标区块重新进入模拟范围后，队列按游戏时间衔接推进并完成下落/扩散/破坏。
    let near = BTreeSet::from([[0, 0, 0]]);
    for step in 11..=20 {
        let p = state.advance_in(&host, step * 100, Some(&near));
        host.apply(&p);
    }
    assert_ne!(host.get(sand_pos), host.sand, "沙块恢复后应落下");
    assert_eq!(host.get(flower_pos), air(), "失支植物恢复后应被破坏");
    assert_eq!(
        host.get([1, 0, 0]),
        host.reg.fluid_block(host.water, 7).unwrap()
    );
}
