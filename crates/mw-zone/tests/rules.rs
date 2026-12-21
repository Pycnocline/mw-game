//! 排队与借用规则。
use mw_zone::*;

fn cap(units: u32) -> Capacity {
    Capacity {
        units,
        per_request: 4,
        slots: 2,
    }
}

fn req(key: u64, cost: u32) -> Request {
    Request {
        key,
        cost,
        class: Priority::Normal,
        slot: false,
    }
}

fn link(a: u32, b: u32, units: u32) -> Boundary {
    Boundary {
        a: ZoneId(a),
        b: ZoneId(b),
        units,
        open: true,
    }
}

fn run(s: &mut Scheduler, ms: u64) -> Vec<(u64, u64)> {
    let mut done = Vec::new();
    s.advance(ms, &mut done);
    done.iter().map(|d| (d.key, d.at_ms)).collect()
}

#[test]
fn per_request_cap_and_order() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(8));
    assert!(s.submit(ZoneId(1), req(1, 12)));
    assert!(s.submit(ZoneId(1), req(2, 4)));
    assert!(!s.submit(ZoneId(1), req(2, 4)), "同一标识只排一条");
    assert!(!s.submit(ZoneId(9), req(3, 4)));
    // 第 1 条每刻最多 4 份，要 3 刻；第 2 条第一刻就做完。
    assert_eq!(run(&mut s, 1_000), vec![(2, 50), (1, 150)]);
    assert_eq!(s.next_event_ms(), None);
}

#[test]
fn priority_goes_first() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4));
    let class = |key, class| Request {
        class,
        ..req(key, 4)
    };
    s.submit(ZoneId(1), class(1, Priority::Background));
    s.submit(ZoneId(1), class(2, Priority::Normal));
    s.submit(ZoneId(1), class(3, Priority::Protected));
    assert_eq!(run(&mut s, 150), vec![(3, 50), (2, 100), (1, 150)]);
}

#[test]
fn borrowing_is_one_hop_and_capped() {
    let mut s = Scheduler::new();
    for (id, units) in [(1, 4), (2, 4), (3, 100)] {
        s.set_zone(ZoneId(id), cap(units));
    }
    s.set_boundaries(vec![link(1, 2, 2), link(2, 3, 100)]);
    for key in 0..3 {
        s.submit(ZoneId(1), req(key, 4));
    }
    // 本区 4 份，向 2 借到上限 2 份；3 不相邻，借不到。
    assert_eq!(run(&mut s, 50), vec![(0, 50)]);
    let load = s.load(ZoneId(1)).unwrap();
    assert_eq!(
        (load.borrowed, load.queued, load.limit),
        (2, 2, Limit::Boundary)
    );
    assert_eq!(s.load(ZoneId(2)).unwrap().lent, 2);
    s.set_boundaries(vec![Boundary {
        open: false,
        ..link(1, 2, 2)
    }]);
    // 断开后只剩本区 4 份：做完第 1 条剩下的 2 份，第 2 条要到下一刻。
    assert_eq!(run(&mut s, 100), vec![(1, 100)]);
    assert_eq!(run(&mut s, 150), vec![(2, 150)]);
    assert_eq!(s.load(ZoneId(1)).unwrap().borrowed, 2);
}

#[test]
fn lender_serves_itself_first() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4));
    s.set_zone(ZoneId(2), cap(4));
    s.set_boundaries(vec![link(1, 2, 6)]);
    s.submit(ZoneId(1), req(1, 4));
    s.submit(ZoneId(1), req(2, 4));
    s.submit(ZoneId(2), req(3, 4));
    assert_eq!(run(&mut s, 100), vec![(1, 50), (3, 50), (2, 100)]);
}

#[test]
fn zone_without_hub_borrows() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(0));
    s.submit(ZoneId(1), req(1, 4));
    assert_eq!(s.next_event_ms(), None, "没有算力也借不到时不唤醒");
    assert_eq!(s.load(ZoneId(1)).unwrap().limit, Limit::Capacity);
    s.set_zone(ZoneId(2), cap(4));
    s.set_boundaries(vec![link(1, 2, 6)]);
    assert_eq!(s.next_event_ms(), Some(50));
    assert_eq!(run(&mut s, 50), vec![(1, 50)]);
}

#[test]
fn slots_do_not_block_the_queue() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), Capacity { slots: 1, ..cap(8) });
    let order = |key| Request {
        slot: true,
        ..req(key, 4)
    };
    s.submit(ZoneId(1), order(1));
    s.submit(ZoneId(1), order(2));
    s.submit(ZoneId(1), req(3, 4));
    assert_eq!(run(&mut s, 500), vec![(1, 50), (3, 50)]);
    assert_eq!(s.next_event_ms(), None);
    assert_eq!(s.load(ZoneId(1)).unwrap().limit, Limit::Slots);
    assert!(!s.submit(ZoneId(1), order(1)), "还占着位");
    assert!(s.release(1));
    assert_eq!(run(&mut s, 550), vec![(2, 550)]);
    assert!(s.cancel(2));
    assert!(!s.cancel(2));
}

#[test]
fn retarget_keeps_order_and_progress() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4));
    s.set_zone(ZoneId(2), cap(4));
    s.submit(ZoneId(1), req(1, 8));
    s.submit(ZoneId(2), req(2, 4));
    assert_eq!(run(&mut s, 50), vec![(2, 50)]);
    s.submit(ZoneId(2), req(3, 4));
    assert!(s.retarget(1, ZoneId(2)));
    // 请求 1 提交得早，挪过去仍排在 3 前面，只差 4 份。
    assert_eq!(run(&mut s, 150), vec![(1, 100), (3, 150)]);
}

#[test]
fn removing_a_zone_returns_unfinished_requests() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4));
    s.submit(ZoneId(1), req(1, 8));
    s.submit(ZoneId(1), req(2, 3));
    run(&mut s, 50);
    let left = s.remove_zone(ZoneId(1));
    assert_eq!(left, vec![req(1, 4), req(2, 3)]);
    assert_eq!(s.next_event_ms(), None);
    s.set_zone(ZoneId(2), cap(4));
    assert!(s.submit(ZoneId(2), left[0]));
}

#[test]
fn bad_bytes_are_rejected() {
    let mut s = Scheduler::new();
    s.set_zone(ZoneId(1), cap(4));
    s.submit(ZoneId(1), req(1, 8));
    let bytes = s.save();
    for n in 0..bytes.len() {
        assert!(Scheduler::restore(&bytes[..n]).is_err(), "长度 {n}");
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert_eq!(
        Scheduler::restore(&extra).err(),
        Some(RestoreError::Corrupt)
    );
}

#[test]
fn unrelated_zones_do_not_change_who_borrows() {
    let play = |noise: bool| {
        let mut s = Scheduler::new();
        s.set_zone(ZoneId(10), cap(4));
        for id in [2, 3] {
            s.set_zone(ZoneId(id), cap(0));
        }
        s.set_boundaries(vec![link(2, 10, 9), link(3, 10, 9)]);
        for id in [1, 4] {
            s.set_zone(ZoneId(id), cap(1));
        }
        s.submit(ZoneId(2), req(2, u32::MAX));
        s.submit(ZoneId(3), req(3, 4));
        let mut done = Vec::new();
        for tick in 1..=200 {
            if noise && tick % 2 == 1 {
                s.submit(ZoneId(1), req(100 + tick, 2));
                s.submit(ZoneId(4), req(1_000 + tick, 2));
            }
            s.advance(tick * TICK_MS, &mut done);
        }
        done.iter().find(|d| d.key == 3).map(|d| d.at_ms)
    };
    let quiet = play(false);
    assert!(quiet.is_some_and(|at| at <= 100), "{quiet:?}");
    assert_eq!(play(true), quiet);
}

#[test]
fn tampered_saves_do_not_load() {
    let mut s = Scheduler::new();
    for id in [1, 2] {
        s.set_zone(ZoneId(id), cap(4));
    }
    s.submit(ZoneId(1), req(1, 8));
    s.submit(ZoneId(2), req(2, 8));
    let good = s.save();
    // 尾部两条请求记录各 35 字节：seq 在记录内偏移 14，标志在偏移 26。
    let second = good.len() - 35;
    let first = second - 35;
    for (offset, value) in [
        (second + 14, good[first + 14]),
        (first + 26, 2),
        (8, 0xff),
        (16, 0xff),
    ] {
        let mut bad = good.clone();
        bad[offset] = value;
        assert_eq!(
            Scheduler::restore(&bad).err(),
            Some(RestoreError::Corrupt),
            "偏移 {offset}"
        );
    }
}
