use super::*;
use mw_trace::Thread;

const MS: u64 = 1_000_000;

fn zone(site: u32, start: u64, end: u64) -> Record {
    Record {
        start: start * MS,
        end: end * MS,
        site,
        kind: Kind::Zone,
        arg: 0,
    }
}

fn frame(number: u64, start: u64, end: u64) -> Record {
    Record {
        kind: Kind::Frame,
        arg: number,
        ..zone(0, start, end)
    }
}

fn capture(threads: Vec<(&str, Vec<Record>)>) -> Capture {
    let site = |name: &str| SiteInfo {
        name: name.into(),
        file: String::new(),
        line: 0,
    };
    let lane = |(name, records): (&str, Vec<Record>)| Thread {
        name: name.into(),
        records,
    };
    Capture {
        meta: Vec::new(),
        sites: ["帧", "外", "内", "后台"].map(site).into(),
        threads: threads.into_iter().map(lane).collect(),
    }
}

#[test]
fn nesting_and_own_time_come_back_from_flat_records() {
    // 记录按结束先后写入，内层先到。
    let t = Timeline::new(capture(vec![(
        "main",
        vec![
            zone(2, 2, 4),
            zone(2, 5, 6),
            zone(1, 1, 10),
            zone(1, 12, 13),
        ],
    )]));
    let lane = &t.lanes[0];
    let shape: Vec<_> = lane
        .bars
        .iter()
        .map(|b| (b.site, b.depth, b.own / MS))
        .collect();
    assert_eq!(shape, [(1, 0, 6), (2, 1, 2), (2, 1, 1), (1, 0, 1)]);
    assert_eq!((lane.depth, t.start, t.end), (2, MS, 13 * MS));
    let total: u64 = lane.slices.iter().map(|s| s.end - s.start).sum();
    assert_eq!(total, 10 * MS, "片段不重不漏");
    assert!(lane.slices.windows(2).all(|w| w[0].end <= w[1].start));
}

#[test]
fn overlapping_records_are_never_counted_twice() {
    // 自己掐表补记的两段可能部分重叠。
    let t = Timeline::new(capture(vec![("main", vec![zone(1, 0, 6), zone(2, 4, 9)])]));
    let own: u64 = t.lanes[0].bars.iter().map(|b| b.own).sum();
    assert_eq!(own, 9 * MS);
}

#[test]
fn stats_clip_to_the_asked_range() {
    let t = Timeline::new(capture(vec![
        ("main", vec![zone(2, 2, 4), zone(1, 0, 10)]),
        ("worker", vec![zone(2, 0, 8)]),
    ]));
    let s = t.stats(3 * MS..5 * MS);
    let find = |site| *s.iter().find(|s| s.site == site).unwrap();
    assert_eq!(
        (find(1).total / MS, find(1).own / MS, find(1).count),
        (2, 1, 0)
    );
    assert_eq!((find(2).total / MS, find(2).own / MS), (3, 3));
    assert_eq!(find(2).max / MS, 8);
}

#[test]
fn the_slow_frame_names_what_was_unusual() {
    let mut main = Vec::new();
    for i in 0..9 {
        main.push(zone(1, i * 10, i * 10 + 5));
        main.push(frame(i, i * 10, i * 10 + 10));
    }
    main.push(zone(2, 95, 125));
    main.push(zone(1, 90, 130));
    main.push(frame(9, 90, 130));
    // 跨帧的后台任务要按帧切开。
    let t = Timeline::new(capture(vec![
        ("stream-0", vec![zone(3, 85, 95)]),
        ("main", main),
    ]));
    assert_eq!(t.lanes[0].name, "main", "有帧标记的排第一");
    let slow = t.slowest(1)[0];
    assert_eq!(t.frames[slow].number, 9);
    let blame = t.blame(slow);
    let got: Vec<_> = blame
        .iter()
        .map(|b| (t.name(b.site), b.ms, b.usual))
        .collect();
    // 前两条并列，都多出 5 毫秒，次序不重要。
    assert_eq!(got[0], ("内", 30., 0.));
    assert!(got.contains(&("外", 10., 5.)) && got.contains(&("后台", 5., 0.)));
    assert_eq!(t.blame(999), []);
}

fn run(cost: u64, wobble: u64) -> Timeline {
    let mut main = Vec::new();
    let mut at = 0;
    for i in 0..50 {
        let busy = cost + if i / 10 % 2 == 0 { wobble } else { 0 };
        main.push(zone(1, at, at + busy));
        main.push(frame(i, at, at + 40));
        at += 40;
    }
    let pool = |i: u64| vec![zone(3, i * 40, i * 40 + 20)];
    Timeline::new(capture(vec![
        ("main", main),
        ("stream-0", pool(0)),
        ("stream-1", pool(1)),
    ]))
}

#[test]
fn only_changes_beyond_the_wobble_are_called_real() {
    let find = |c: Vec<Change>, name: &str| c.into_iter().find(|c| c.name == name).unwrap();
    let c = compare(&run(20, 0), &run(10, 0));
    assert_eq!(c[0].name, "整帧");
    let changed = find(c, "外");
    assert_eq!(
        (changed.old, changed.new, changed.verdict),
        (20., 10., Verdict::Faster)
    );
    assert_eq!(
        find(compare(&run(10, 0), &run(20, 0)), "外").verdict,
        Verdict::Slower
    );
    assert_eq!(
        find(compare(&run(10, 8), &run(14, 8)), "外").verdict,
        Verdict::Unclear
    );
    let pool: Vec<_> = compare(&run(1, 0), &run(1, 0))
        .into_iter()
        .filter(|c| c.lane == "stream")
        .collect();
    assert_eq!(pool.len(), 1, "同一线程池并成一类");
}

#[test]
fn an_empty_capture_is_fine() {
    let t = Timeline::new(Capture::default());
    assert!(t.stats(0..1).is_empty() && t.slowest(3).is_empty() && t.blame(0).is_empty());
    assert!(compare(&t, &t).is_empty());
}

#[test]
fn slow_samples_become_curves_and_do_not_stretch_the_timeline() {
    let plot = |at: u64, value: f64| Record {
        kind: Kind::Plot,
        arg: value.to_bits(),
        ..zone(3, at, at)
    };
    // 取样留得久，泳道里的分段只有最近一点。
    let samples = vec![
        plot(3000, 9.),
        plot(1000, 5.),
        plot(2000, 4.),
        plot(4000, 10.),
    ];
    let main = vec![zone(1, 3990, 4000), plot(5000, f64::NAN)];
    let t = Timeline::new(capture(vec![("main", main), ("数值", samples)]));
    assert_eq!((t.start, t.end), (3990 * MS, 4000 * MS));
    assert_eq!(t.lanes.len(), 1, "只有数值的泳道不画条");
    let [s] = &t.series[..] else {
        panic!("应只有一条曲线：{:?}", t.series);
    };
    let at: Vec<u64> = s.points.iter().map(|p| p.0 / MS).collect();
    assert_eq!(at, [1000, 2000, 3000, 4000]);
    assert_eq!((s.last(), s.change(), s.ends()), (10., 5., (4., 10.)));
    let step = Step {
        at: 3000 * MS,
        by: 5.,
    };
    assert_eq!(s.biggest_rise(), Some(step));
    let values = [0, 1500, 2000, 9000].map(|at| s.value_at(at * MS));
    assert_eq!(values, [5., 5., 4., 10.]);
}

#[test]
fn waiting_is_kept_apart_from_work() {
    let mut c = capture(vec![(
        "main",
        vec![
            frame(0, 0, 40),
            zone(1, 10, 38),
            zone(2, 20, 36),
            frame(1, 40, 60),
            zone(1, 60, 95),
            frame(2, 60, 100),
        ],
    )]);
    c.sites[1].name = WAITS[0].into();
    c.sites[2].name = WAITS[1].into();
    let t = Timeline::new(c);
    let busy: Vec<_> = t.frames.iter().map(FrameSpan::busy_ms).collect();
    assert_eq!(busy, [12., 20., 5.]);
    assert_eq!(t.slowest(1), [1], "等得久的不算慢");
}
