//! 砂床浇铸：每套铸模都能一锅灌满，挖坏、配错都不出货，手艺记住后能照做，存档往返一致。

use mw_casting::*;

/// 从 `a` 到 `b` 挖一条直槽，含两端。
fn line(bed: &mut Bed, a: Cell, b: Cell) {
    for y in a.1.min(b.1)..=a.1.max(b.1) {
        for x in a.0.min(b.0)..=a.0.max(b.0) {
            bed.dig((x, y), true);
        }
    }
}

fn tools() -> Bed {
    let mut bed = Bed::default();
    line(&mut bed, (1, 8), (16, 8));
    line(&mut bed, (9, 5), (9, 7));
    line(&mut bed, (16, 5), (16, 7));
    line(&mut bed, (12, 9), (12, 10));
    bed
}

fn bell() -> Bed {
    let mut bed = Bed::default();
    assert!(bed.select(1));
    bed.tin = 3;
    line(&mut bed, (1, 8), (14, 8));
    line(&mut bed, (7, 9), (7, 11));
    line(&mut bed, (12, 9), (12, 11));
    line(&mut bed, (12, 11), (21, 11));
    bed
}

fn ingots() -> Bed {
    let mut bed = Bed::default();
    assert!(bed.select(2));
    line(&mut bed, (1, 8), (20, 8));
    for x in [5, 10, 15, 20] {
        line(&mut bed, (x, 6), (x, 10));
    }
    bed
}

#[test]
fn every_layout_can_be_cast_in_one_pour() {
    let beds = [tools(), bell(), ingots()];
    assert_eq!(beds.len(), LAYOUTS.len());
    for bed in beds {
        let p = bed.pour();
        assert!(
            p.done(),
            "{} {:?} {:?}",
            bed.layout().key,
            p.filled,
            p.flow.stop
        );
        assert!(p.flow.order.len() as u32 <= bed.layout().pot);
        assert_eq!(p, bed.pour(), "同样的砂床结果一样");
    }
}

#[test]
fn molds_stay_inside_and_apart() {
    for l in LAYOUTS {
        let cells = (0..H).flat_map(|y| (0..W).map(move |x| (x, y)));
        for c in cells {
            assert!(l.molds.iter().filter(|m| m.has(c)).count() <= 1, "{c:?}");
        }
        let inside: u32 = (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .filter(|c| l.mold_at(*c).is_some())
            .count() as u32;
        assert_eq!(inside, l.molds.iter().map(Mold::size).sum::<u32>());
        assert_eq!(l.mold_at(SPOUT), None);
        assert!((0..=MAX_TIN).any(|t| {
            let p = tin_permille(l.copper, t);
            (l.good.0..=l.good.1).contains(&p)
        }));
    }
}

#[test]
fn bad_channels_and_bad_alloys_are_remelted() {
    assert_eq!(Bed::default().pour().filled, [0, 0, 0], "没挖槽就流不出去");

    let mut soft = tools();
    soft.tin = 0;
    assert_eq!(soft.pour().alloy, Alloy::Soft);
    let mut brittle = tools();
    brittle.tin = 3;
    let p = brittle.pour();
    assert!(p.full && p.alloy == Alloy::Brittle && !p.done());

    // 大钟只从左边进料，铜水绕过钟顶之前就凉了。
    let mut one_side = bell();
    for x in 12..=21 {
        one_side.dig((x, 11), false);
    }
    let p = one_side.pour();
    assert!(!p.full);
    assert_eq!(p.flow.stop, Stop::Cold);

    // 挖得太宽，料都淌在槽里。
    let mut wide = tools();
    line(&mut wide, (1, 6), (8, 10));
    let p = wide.pour();
    assert!(!p.full);
    assert_eq!(p.flow.stop, Stop::Empty);
}

#[test]
fn molds_and_the_spout_cannot_be_dug() {
    let mut bed = Bed::default();
    for c in [SPOUT, (8, 1), (W, 0), (0, H)] {
        assert!(!bed.dig(c, true), "{c:?}");
    }
    assert!(bed.dig((1, 8), true));
    assert!(!bed.dig((1, 8), true));
    assert_eq!(bed.cut().count(), 1);
    assert!(!bed.select(LAYOUTS.len()));
    assert!(bed.select(1));
    assert_eq!(bed.cut().count(), 0, "换铸模就抹平");
}

#[test]
fn one_good_pour_is_remembered_and_survives_saving() {
    let (a, b) = ([3, -7, 9], [0, 60, 0]);
    let mut beds = Beds::default();
    assert!(beds.is_empty());
    beds.set(a, Bed::default());
    assert!(!beds.pour(a).done());
    assert!(!beds.recall(b, 0), "没铸成过不会");
    beds.set(a, tools());
    assert!(beds.pour(a).done());
    beds.remove(a);
    assert!(beds.recall(b, 0), "拆了砂床手艺还在");
    assert!(beds.pour(b).done());
    assert!(beds.learned(1).is_none());

    beds.set(a, bell());
    let bytes = beds.encode();
    assert_eq!(Beds::decode(&bytes).unwrap(), beds);
    assert!(Beds::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut long = bytes.clone();
    long.push(0);
    assert!(Beds::decode(&long).is_err());
}
