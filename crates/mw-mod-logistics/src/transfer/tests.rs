//! 用全量对时、整队首轮和完整快照核对增量调度，保持登记顺序与旧存档一致。
use super::*;
use crate::LogisticsSnapshot;
use mw_runtime::System;

// 独立执行原有全量算法。重试沿登记顺序遍历邻线，不读取增量索引。
fn full_command(sys: &mut LogisticsSystem, now: u64, cmd: &[u8]) -> Result<Vec<u8>, String> {
    let result = sys.exec_cmd(now, cmd)?;
    for entry in &mut sys.item_links {
        ItemLinkEntry::align(&mut entry.link.line, now);
    }
    let mut queue: VecDeque<_> = (0..sys.item_links.len()).collect();
    let mut waiting = vec![true; queue.len()];
    while let Some(i) = queue.pop_front() {
        waiting[i] = false;
        let line = &mut sys.item_links[i];
        let (freed, delivered) = line.hand_off();
        let (src, dst) = (line.src_pos, line.dst_pos);
        for incoming in [true, false] {
            for (id, entry) in sys.item_links.iter().enumerate() {
                let affected = if incoming {
                    freed && entry.dst_pos == src
                } else {
                    delivered && entry.src_pos == dst
                };
                if affected && !waiting[id] {
                    queue.push_back(id);
                    waiting[id] = true;
                }
            }
        }
    }
    sys.fluid_running = sys
        .fluid_links
        .iter()
        .any(|e| e.link.line.in_transit() > 0 || e.link.src.read().unwrap().amount() > 0);
    sys.now_ms = now;
    Ok(result)
}

#[derive(Default)]
struct Pair {
    live: LogisticsSystem,
    full: LogisticsSystem,
    view: LogisticsSnapshot,
}

impl Pair {
    fn send(&mut self, now: u64, cmd: &str) {
        let bytes = cmd.as_bytes();
        let response = self.live.command(now, bytes);
        assert_eq!(response, full_command(&mut self.full, now, bytes), "{cmd}");
        self.live.refresh_snapshot(&mut self.view);
        assert_eq!(self.view, self.full.snapshot(), "{now} {cmd}");
        assert_eq!(self.live.save(), self.full.save(), "{now} {cmd}");
        assert_eq!(
            self.live.wake_after_command(now),
            self.full.wake_after_command(now),
            "{now} {cmd}"
        );
    }
}

#[test]
fn competing_deliveries_cycles_and_unlink_match_each_full_scan() {
    let mut pair = Pair::default();
    for x in [2, 0, 4, 3, 1] {
        pair.send(0, &format!("chest_add {x} 0 0 2 3"));
    }
    for (src, dst) in [(1, 3), (0, 1), (2, 1), (1, 4), (3, 0), (4, 2), (1, 3)] {
        pair.send(0, &format!("link_item {src} 0 0 {dst} 0 0 1 1"));
    }
    // 错开的投料与封路造成同刻竞争、半包交付及多轮反压传播。
    let mut now = 0;
    for n in 0..140 {
        now += [0, 1, 99, 0, 400, 500, 1500][n % 7];
        let x = (3 * n + n / 5) % 5;
        let item = 1 + n % 3;
        pair.send(now, &format!("chest_put {x} 0 0 {item} 5"));
        if n % 11 == 3 {
            pair.send(now, "unlink_item 1 0 0 3 0 0");
            pair.send(now, "link_belt 1 0 0 3 0 0 2 0");
        }
        if n % 17 == 2 {
            pair.live = pair.live.restore(1, &pair.live.save()).unwrap();
            pair.view = pair.live.snapshot();
        }
    }
}

#[test]
fn deferred_clocks_and_snapshots_match_before_deadlines_and_after_reload() {
    let mut pair = Pair::default();
    for cmd in [
        "chest_add 0 0 0 2 64",
        "chest_add 1 0 0 2 64",
        "chest_add 2 0 0 2 64",
        "chest_put 0 0 0 1 5",
        "link_item 0 0 0 1 0 0 2 0",
        "link_item 1 0 0 2 0 0 1 1",
    ] {
        pair.send(0, cmd);
    }
    let saved = pair.view.clone();
    let untouched = pair.view.chests[0].contents.as_ptr();
    for (now, cmd) in [
        (1, "tank_add 2 2 2 1000"),
        (2, "tank_add 1 2 2 1000"),
        (3, "link_fluid 1 2 2 2 2 2 2 0"),
        (4, "tank_fill 1 2 2 1 1000"),
        (6, "tank_fill 1 2 2 2 1000"),
        (8, "tag_set 4 0 0 1"),
        (999, "tag_clear 4 0 0"),
    ] {
        pair.send(now, cmd);
        assert_eq!(untouched, pair.view.chests[0].contents.as_ptr());
    }
    assert_eq!(pair.live.item_links[0].link.line.now_ms(), 0);
    pair.live = pair.live.restore(1, &pair.live.save()).unwrap();
    assert_eq!(pair.live.item_links[0].link.line.now_ms(), 999);
    pair.view = pair.live.snapshot();
    pair.send(1_000, "chest_put 0 0 0 1 8");
    pair.send(2_000, "unlink_fluid 1 2 2 2 2 2");
    pair.send(2_300, "unlink_item 0 0 0 1 0 0");
    pair.send(2_300, "unlink_item 0 0 0 1 0 0");
    assert_eq!(saved.chests[0].total, 1);
    assert_eq!(saved.items_in_transit, 4);
}

#[test]
fn adding_one_independent_line_never_revisits_existing_lines() {
    let mut sys = LogisticsSystem::empty();
    let mut view = sys.snapshot();
    for i in 0..128 {
        for y in 0..=1 {
            sys.command(0, format!("chest_add {i} {y} 0 1 64").as_bytes())
                .unwrap();
        }
        sys.command(0, format!("chest_put {i} 0 0 1 4").as_bytes())
            .unwrap();
        sys.command(0, format!("link_item {i} 0 0 {i} 1 0 1 1").as_bytes())
            .unwrap();
        assert_eq!(sys.changes.lines, BTreeSet::from([i]));
        sys.refresh_snapshot(&mut view);
    }
    assert_eq!(view, sys.snapshot());
    assert_eq!(view.items_in_transit, 512);
}

#[test]
fn fluid_wake_updates_on_first_fill_last_unlink_and_reconnect() {
    let mut pair = Pair::default();
    for cmd in [
        "tank_add 0 0 0 1000",
        "tank_add 1 0 0 1000",
        "tank_add 2 0 0 1000",
        "link_fluid 0 0 0 1 0 0 1 0",
        "link_fluid 0 0 0 2 0 0 1 0",
        "tank_fill 1 0 0 1 500",
        "tank_fill 0 0 0 1 500",
        "unlink_fluid 0 0 0 1 0 0",
        "unlink_fluid 0 0 0 2 0 0",
        "link_fluid 1 0 0 2 0 0 2 1",
    ] {
        pair.send(7, cmd);
    }
    let loaded = pair.live.restore(1, &pair.live.save()).unwrap();
    assert_eq!(loaded.wake_after_command(7), Some(mw_runtime::Wake::At(50)));
}

#[test]
fn deadline_beyond_the_clock_cannot_wake_in_the_past() {
    for (now, expected) in [
        (u64::MAX - 500, mw_runtime::Wake::At(u64::MAX)),
        (u64::MAX - 1, mw_runtime::Wake::Idle),
    ] {
        let mut sys = LogisticsSystem::empty();
        for cmd in [
            "chest_add 0 0 0 1 64",
            "chest_add 1 0 0 1 64",
            "link_item 0 0 0 1 0 0 1 1",
        ] {
            sys.command(0, cmd.as_bytes()).unwrap();
        }
        sys.command(now, b"chest_put 0 0 0 1 1").unwrap();
        assert_eq!(sys.wake_after_command(now), Some(expected));
        assert_eq!(sys.snapshot().items_in_transit, 1);
        let loaded = sys.restore(1, &sys.save()).unwrap();
        assert_eq!(loaded.wake_after_command(now), Some(expected));
    }
}

#[test]
fn simultaneous_handoffs_preserve_order_and_rearm_every_busy_line() {
    let mut pair = Pair::default();
    for x in 0..=8 {
        pair.send(0, &format!("chest_add {x} 0 0 1 64"));
        if x < 8 {
            pair.send(0, &format!("chest_put {x} 0 0 1 4"));
        }
    }
    for x in 0..8 {
        pair.send(0, &format!("link_item {x} 0 0 {} 0 0 1 1", x + 1));
    }
    let cells = pair.view.chests[4].contents.as_ptr();
    for step in 1..=8 {
        let now = step * 500;
        pair.send(now, "tag_set 0 0 0 1");
        assert_eq!(pair.view.items_stored, step * 4);
        assert_eq!(pair.view.items_in_transit, (8 - step) * 4);
        assert_eq!(cells, pair.view.chests[4].contents.as_ptr());
        let expected = (step < 8).then_some(now + 500);
        assert_eq!(pair.live.next_item_ms(), expected);
    }
}

#[test]
fn random_unlinks_match_each_full_scan() {
    let mut pair = Pair::default();
    for x in 0..9 {
        pair.send(0, &format!("chest_add {x} 0 0 2 8"));
    }
    let mut dice = 11u64;
    let mut roll = |n: u64| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (dice >> 33) % n
    };
    let mut links: Vec<(u64, u64)> = Vec::new();
    let (mut now, mut cuts) = (0, 0);
    for _ in 0..2_500 {
        now += [0, 0, 1, 99, 400, 500, 1_500][roll(7) as usize];
        let (a, b) = (roll(9), roll(9));
        match roll(6) {
            0 | 1 if a != b => {
                let cmd = format!("link_item {a} 0 0 {b} 0 0 {} {}", 1 + roll(3), roll(2));
                pair.send(now, &cmd);
                links.push((a, b));
            }
            2 if !links.is_empty() => {
                let (a, b) = links.remove(roll(links.len() as u64) as usize);
                let cmd = format!("unlink_item {a} 0 0 {b} 0 0");
                // 同一次发布前拆掉的线可能多于一条，也可能还没发布过。
                if roll(2) == 0 {
                    let bytes = cmd.as_bytes();
                    let old = pair.live.command(now, bytes);
                    assert_eq!(old, full_command(&mut pair.full, now, bytes));
                } else {
                    pair.send(now, &cmd);
                }
                cuts += 1;
            }
            _ => pair.send(now, &format!("chest_put {a} 0 0 {} 5", 1 + roll(3))),
        }
    }
    assert!(cuts > 200, "{cuts}");
}
