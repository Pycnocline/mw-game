use super::*;
use Mark::{Differs, Moved, Still};

fn track(items: &[&[(&str, &[u8])]]) -> Track {
    let at = |(i, items): (usize, &&[(&str, &[u8])])| {
        let all = items.iter().map(|(n, b)| ((*n).to_owned(), b.to_vec()));
        (i as u64 * 50, all.collect())
    };
    items.iter().enumerate().map(at).collect()
}

fn sample() -> Part {
    let a = track(&[
        &[("idle", b"0"), ("p", b"1"), ("q", b"abc"), ("run", b"1")],
        &[("idle", b"0"), ("p", b"1"), ("q", b"abc"), ("run", b"2")],
        &[("idle", b"0"), ("p", b"2"), ("q", b"abc"), ("run", b"3")],
    ]);
    let b = track(&[
        &[("idle", b"0"), ("p", b"1"), ("q", b"abc"), ("run", b"1")],
        &[("idle", b"0"), ("p", b"1"), ("q", b"abd"), ("run", b"2")],
        &[("idle", b"0"), ("q", b"abc"), ("run", b"3")],
    ]);
    Part::new(&a, &b)
}

#[test]
fn rows_show_when_each_system_moves_and_when_it_splits() {
    let part = sample();
    assert_eq!(part.times, [0, 50, 100]);
    let got: Vec<_> = part
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.marks.clone()))
        .collect();
    assert_eq!(
        got,
        [
            // 后来又一样了，仍算不同过；重新一样的那一刻和左边上一次相比没变。
            ("q", vec![Still, Differs, Still]),
            ("p", vec![Still, Still, Differs]),
            ("run", vec![Still, Moved, Moved]),
            ("idle", vec![Still; 3]),
        ]
    );
    let (at, rows) = part.first().unwrap();
    assert_eq!((at, rows.len(), rows[0].name.as_str()), (50, 1, "q"));
    let first = |i: usize| part.rows[i].first.unwrap();
    assert_eq!((first(0).sizes, first(0).offset), ([Some(3); 2], 2));
    assert_eq!((first(1).sizes, first(1).offset), ([Some(1), None], 0));
    assert_eq!(part.moved(), 3);
}

#[test]
fn identical_runs_have_no_first_difference() {
    let a = track(&[&[("p", b"1")], &[("p", b"1")]]);
    let part = Part::new(&a, &a);
    assert_eq!((part.first(), part.moved()), (None, 0));
    assert_eq!(Part::new(&Track::new(), &Track::new()).first(), None);
}

#[test]
fn text_round_trips_and_damage_is_refused() {
    let report = Report {
        world: "展示 世界".into(),
        runs: ["20x1".into(), "60x4".into()],
        parts: vec![sample(), Part::default()],
    };
    let text = report.encode();
    assert_eq!(Report::decode(&text).as_ref(), Ok(&report));
    assert!(Report::decode("别的文件").is_err());
    // 标记个数、第一处不同和时刻必须对得上，界面才能放心按下标取。
    assert!(Report::decode(&text.replace("\t.X.\t1", "\t.X.\t2")).is_err());
    assert!(Report::decode(&text.replace("\t.X.", "\t.X")).is_err());
    assert!(Report::decode(&text.replace("part\t0", "part\tx")).is_err());
}
