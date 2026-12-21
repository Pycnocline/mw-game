//! 每个流体步都与逐线推进的参照系统核对：移动标记、在途总量、脏储罐和存档字节。
use super::*;
use mw_runtime::System;
use std::collections::BTreeSet;

// 不用休眠索引，每条线都锁两端走一步。
fn full_tick(sys: &mut LogisticsSystem) -> (bool, BTreeSet<mw_world::BlockPos>) {
    let (mut moved, mut tanks) = (false, BTreeSet::new());
    for e in &mut sys.fluid_links {
        let mut src = e.link.src.write().unwrap();
        let mut dst = e.link.dst.write().unwrap();
        let before = (src.amount(), dst.amount(), e.link.line.volumes().to_vec());
        e.link.line.advance(TICK_MS, &mut src, &mut dst);
        if before.0 != src.amount() {
            tanks.insert(e.src_pos);
        }
        if before.1 != dst.amount() {
            tanks.insert(e.dst_pos);
        }
        moved |= before != (src.amount(), dst.amount(), e.link.line.volumes().to_vec());
    }
    (moved, tanks)
}

fn send(systems: [&mut LogisticsSystem; 2], cmd: &str) {
    let [a, b] = systems.map(|s| s.exec_cmd(0, cmd.as_bytes()));
    assert!(a.is_ok(), "{cmd} {a:?}");
    assert_eq!(a, b, "{cmd}");
}

#[test]
fn fluid_steps_match_ticking_every_line() {
    let (mut live, mut full) = (LogisticsSystem::empty(), LogisticsSystem::empty());
    for x in 0..6 {
        send(
            [&mut live, &mut full],
            &format!("tank_add {x} 0 0 {}", 900 + x * 700),
        );
    }
    // 前五条首尾相接，再加两条抢同一来源的旁路。
    let links = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (0, 3), (5, 2)];
    for (n, (a, b)) in links.into_iter().enumerate() {
        let segs = 1 + n % 4;
        let cmd = format!("link_fluid {a} 0 0 {b} 0 0 {segs} {}", n % 3);
        send([&mut live, &mut full], &cmd);
    }
    for step in 0..600 {
        match step {
            0 | 150 => send([&mut live, &mut full], "tank_fill 0 0 0 1 800"),
            90 => send([&mut live, &mut full], "tank_fill 4 0 0 1 3000"),
            300 => send([&mut live, &mut full], "unlink_fluid 3 0 0 4 0 0"),
            310 => send([&mut live, &mut full], "link_fluid 3 0 0 4 0 0 9 1"),
            320 => send([&mut live, &mut full], "tank_fill 2 0 0 1 500"),
            _ => {}
        }
        live.changes = Default::default();
        let moved = live.fluid_tick();
        let (reference, tanks) = full_tick(&mut full);
        assert_eq!(moved, reference, "第 {step} 步");
        assert_eq!(live.changes.tanks, tanks, "第 {step} 步");
        let volume: u32 = full
            .fluid_links
            .iter()
            .map(|e| e.link.line.in_transit())
            .sum();
        assert_eq!(live.flow.in_transit, u64::from(volume), "第 {step} 步");
        assert_eq!(live.save(), full.save(), "第 {step} 步");
    }
}
