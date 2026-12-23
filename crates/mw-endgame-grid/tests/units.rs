//! 终局设备经 PowerClient 接电网：验收样例沿用 `docs/design/endgame/` 的数值。
use mw_endgame::catalyst::Forge;
use mw_endgame::resolver::{Blocked, Resolver, Rings, SampleKind, Yield};
use mw_endgame_grid::{CatalystUnit, CollectorUnit, ResolverUnit};
use mw_power::{Port, Power, PowerClient};

fn port() -> Port {
    Port {
        node: 0,
        tier: 7,
        width: 1,
        seq: 0,
    }
}

/// 像世界驱动那样：在设备点名的每个时刻停下，`grant(时刻)` 决定这一刻给不给电。
fn drive(c: &mut dyn PowerClient, until: u64, grant: &dyn Fn(u64) -> bool) {
    let mut now = 0;
    loop {
        let g: Vec<Power> = c
            .requests(now)
            .iter()
            .map(|r| if grant(now) { r.demand } else { 0 })
            .collect();
        c.step(now, &g);
        // 断电开关变化的时刻也要停一下，不然会把整段当成同一种状态。
        let next = c.next_event_ms(now).unwrap_or(until).min(until);
        let edge = (now + 1..=next).find(|&t| grant(t) != grant(now));
        match edge {
            Some(t) if t < next => now = t,
            _ if next > now => now = next,
            _ => break,
        }
        if now >= until {
            let g: Vec<Power> = c
                .requests(now)
                .iter()
                .map(|r| if grant(now) { r.demand } else { 0 })
                .collect();
            c.step(now, &g);
            break;
        }
    }
}

fn kind() -> SampleKind {
    SampleKind {
        item: 100,
        level: 1,
        yields: vec![Yield { item: 1, full: 600 }, Yield { item: 3, full: 15 }],
    }
}

fn unit(c: u8, t: u8, s: u8) -> ResolverUnit {
    let mut u = ResolverUnit::new(
        port(),
        Resolver::new(Rings::new(c, t, s).unwrap(), 1, kind()),
        1_000_000,
    );
    u.add_working_fluid(1_000_000);
    u.add_samples(9);
    u
}

#[test]
fn resolver_power_cut_and_energy() {
    // 配置二：200 秒一批，每秒 5,000，第 80 秒断电，第 300 秒恢复，第 420 秒交付。
    let mut u = unit(1, 2, 1);
    drive(&mut u, 419_999, &|t| !(80_000..300_000).contains(&t));
    assert_eq!(u.batches_done(), 0);
    drive(&mut u, 420_000, &|t| !(80_000..300_000).contains(&t));
    assert_eq!(u.batches_done(), 1, "断电 220 秒后应在第 420 秒交付");
    assert_eq!(u.take_products().get(&3), Some(&12));
    assert_eq!(u.spent_milli(), 1_000_000 * 1000);
}

#[test]
fn resolver_blocked_by_full_output_and_snapshot() {
    let mut u = ResolverUnit::new(
        port(),
        Resolver::new(Rings::new(1, 0, 0).unwrap(), 1, kind()),
        10_000,
    );
    u.add_working_fluid(200_000);
    u.add_samples(1);
    assert_eq!(
        u.blocked(),
        Some(Blocked::OutputSpace { missing_ml: 70_000 })
    );
    assert!(u.requests(0).is_empty());

    let mut v = unit(1, 0, 0);
    drive(&mut v, 600_000, &|_| true);
    let bytes = v.snapshot();
    let mut w = unit(1, 0, 0);
    w.restore(&bytes).unwrap();
    assert_eq!(w.snapshot(), bytes);
    drive(&mut w, 600_000 + 1, &|_| true);
    assert_eq!(w.batches_done(), 2);
    assert_eq!(w.take_products().get(&3), Some(&(10 + 11)));
}

#[test]
fn catalyst_power_scales_with_mode_and_batches() {
    let mut f = Forge::new(2, 1, 100_000, 1_000_000);
    f.converge_array = true;
    let mut u = CatalystUnit::new(port(), f, 100);
    u.order(2);
    // 常规模式：并行 2，两批同时在制，每批 100。
    assert_eq!(u.requests(0)[0].demand, 200);
    let mut f = Forge::new(2, 1, 10_000_000, 100_000_000);
    f.converge_array = true;
    let mut c = CatalystUnit::new(port(), f, 100);
    // 连续开工 2 小时（每 20 秒两批，共 720 批）汇聚度攒满。
    c.order(720);
    drive(&mut c, 7_200_000, &|_| true);
    assert_eq!((c.forge().done, c.focus_permille()), (720, 1_000));
    let before = c.spent_milli();
    c.order(4);
    // 汇聚拉满：并行翻倍到 4，单批功率翻倍，峰值是常规开满的四倍。
    assert_eq!(c.requests(0)[0].demand, 800);
    // drive 的时刻是绝对游戏时间。
    drive(&mut c, 7_220_000, &|_| true);
    assert_eq!(c.forge().done, 724);
    assert_eq!(c.spent_milli() - before, 800 * 20_000);
    let bytes = c.snapshot();
    let mut d = CatalystUnit::new(
        port(),
        {
            let mut f = Forge::new(2, 1, 0, 1_000_000);
            f.converge_array = true;
            f
        },
        100,
    );
    d.restore(&bytes).unwrap();
    assert_eq!(d.snapshot(), bytes);
}

#[test]
fn catalyst_unpowered_still_regenerates_when_idle() {
    let f = Forge::new(1, 1, 2_000, 1_000_000);
    let mut u = CatalystUnit::new(port(), f, 100);
    u.order(1);
    drive(&mut u, 20_000, &|_| true);
    assert_eq!(u.forge().done, 1);
    drive(&mut u, 29_000, &|_| false);
    assert_eq!(u.forge().catalyst_ml, 1_000 + 900);
}

#[test]
fn collector_matches_design() {
    let mut c = CollectorUnit::new(port(), 1);
    drive(&mut c, 3_600_000, &|_| true);
    assert_eq!(c.take(), 12);
    let mut c = CollectorUnit::new(port(), 1);
    drive(&mut c, 3_600_000, &|t| !(1_000_000..1_600_000).contains(&t));
    assert_eq!((c.take(), c.progress_ms()), (10, 0));
    let mut c = CollectorUnit::new(port(), 3);
    drive(&mut c, 3_600_000, &|_| true);
    assert_eq!(c.take(), 36);
    let bytes = c.snapshot();
    let mut d = CollectorUnit::new(port(), 1);
    d.restore(&bytes).unwrap();
    assert_eq!(d.snapshot(), bytes);
}

#[test]
fn collector_snapshot_at_credits_progress_between_events_and_take_up_to_keeps_the_rest() {
    // 一个单元，供电：到 450,000 毫秒产出 1 份，进度 150,000（300,000 毫秒一份）。
    let mut u = CollectorUnit::new(port(), 1);
    let g = [mw_endgame_grid::collector::POWER_PER_UNIT];
    u.step(0, &g);
    // 事件之间（下一次事件在 300,000）存档：快照要算到 250,000，而不是停在 0。
    let mut at = CollectorUnit::new(port(), 1);
    at.restore(&u.snapshot_at(250_000)).unwrap();
    assert_eq!((at.progress_ms(), at.made()), (250_000, 0));
    u.step(450_000, &g);
    assert_eq!((u.progress_ms(), u.made()), (150_000, 1));
    // 容器只装得下 0 份时一份也不取走。
    assert_eq!(u.take_up_to(0), 0);
    assert_eq!(u.take_up_to(5), 1);
    assert_eq!(u.made(), 0);
}

/// 满汇聚时长与分几次推进无关：汇聚度攒满要 2 小时，连续开 2 小时 100 秒，记下 100 秒。
#[test]
fn full_focus_time_does_not_depend_on_step_size() {
    let run = |step: u64| {
        let mut f = Forge::new(1, 0, 10_000_000, 10_000_000);
        f.converge_array = true;
        let mut u = CatalystUnit::new(port(), f, 100);
        u.order(400);
        let mut now = 0;
        u.step(now, &[u64::MAX]);
        while now < 7_300_000 {
            now = (now + step).min(7_300_000);
            u.step(now, &[u64::MAX]);
        }
        u.nodes().full_ms
    };
    assert_eq!(run(1_000), 100_000);
    assert_eq!(run(7_000), 100_000);
}
