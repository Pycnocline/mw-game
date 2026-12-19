//! 原地刷新的快照必须与完整重建逐字段一致，包括表项增减后不残留旧行。

use mw_mod_machine::{AllocStrategy, MachineSystem};
use mw_runtime::System;

#[test]
fn refresh_matches_full_snapshot_after_every_command() {
    let mut sys = MachineSystem::empty(AllocStrategy::Flow);
    let mut kept = sys.snapshot();
    let script = [
        "place_machine 1 2 3 1 2 64",
        "place_machine 5 2 3 1 2 64",
        "place_furnace 4 0 0 40 1 1500 1000 20",
        "furnace_bricks 4 0 0 2",
        "place_rack 7 0 0 4 500",
        "rack_put 7 0 0 3",
        "power 200",
        "remove_machine 1 2 3",
        "remove_machine 5 2 3",
        "nonsense",
    ];
    let mut now = 0;
    for (i, text) in script.iter().enumerate() {
        now += 50;
        let _ = sys.command(now, text.as_bytes());
        sys.refresh_snapshot(&mut kept);
        assert_eq!(kept, sys.snapshot(), "第 {i} 步：{text}");
    }
    assert!(kept.machines.is_empty() && !kept.furnaces.is_empty() && !kept.racks.is_empty());
}
