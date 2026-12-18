//! 终局 05 设计篇的验收样例。
use mw_endgame::archive::*;

fn mat(key: u32, family: u16) -> Material {
    Material {
        key,
        target: 10_000,
        family,
    }
}

#[test]
fn single_material() {
    let mut c = Compressor::new(vec![mat(1, 0)]);
    let mut supply = 25_000u64;
    let made = c.advance(250_000, |_| {
        let ok = supply > 0;
        supply -= ok as u64;
        ok
    });
    assert_eq!(
        made.iter().map(|m| m.at_ms).collect::<Vec<_>>(),
        vec![100_000, 200_000]
    );
    assert_eq!(c.progress(0), 5_000);
}

#[test]
fn alternating_and_save() {
    let mut c = Compressor::new(vec![mat(1, 0), mat(2, 1)]);
    let made = c.advance(199_990, |_| true);
    assert_eq!(
        made,
        vec![CoreMade {
            material: 1,
            at_ms: 199_990
        }]
    );
    assert_eq!(c.progress(1), 9_999);
    // 两次产出之间存档读档，甲不得再发。
    let saved = c.save();
    let mut d = Compressor::new(vec![mat(1, 0), mat(2, 1)]);
    assert!(d.load(saved));
    let made = d.advance(10, |_| true);
    assert_eq!(
        made,
        vec![CoreMade {
            material: 2,
            at_ms: 200_000
        }]
    );
}

#[test]
fn b_stops_and_a_continues() {
    let mut c = Compressor::new(vec![mat(1, 0), mat(2, 1)]);
    c.advance(60_000, |_| true);
    assert_eq!((c.progress(0), c.progress(1)), (3_000, 3_000));
    let made = c.advance(70_000, |i| i == 0);
    assert_eq!(
        made,
        vec![CoreMade {
            material: 1,
            at_ms: 130_000
        }]
    );
    let d = {
        let mut d = Compressor::new(vec![mat(1, 0), mat(2, 1)]);
        assert!(d.load(c.save()));
        d
    };
    assert_eq!(d.progress(1), 3_000);
}

#[test]
fn partial_slot_survives() {
    let mut c = Compressor::new(vec![mat(1, 0)]);
    c.advance(7, |_| true);
    assert_eq!(c.progress(0), 0);
    c.advance(3, |_| true);
    assert_eq!(c.progress(0), 1);
    assert_eq!(c.save().slot_ms, 0);
}

#[test]
fn particle_collector() {
    let mut c = Collector::new(1);
    assert_eq!(c.advance(3_600_000, true), 12);
    let mut c = Collector::new(1);
    let mut n = c.advance(1_000_000, true);
    n += c.advance(600_000, false);
    n += c.advance(2_000_000, true);
    assert_eq!((n, c.progress_ms()), (10, 0));
    let mut c = Collector::new(3);
    assert_eq!(c.advance(3_600_000, true), 36);
}

#[test]
fn atlas_gates_alloy() {
    let mut x = Atlas::new(vec![0, 1, 2, 3, 4, 5]);
    for f in 0..5 {
        x.add(f);
    }
    assert_eq!(x.alloy_check(), Err(Missing::Families(vec![5])));
    x.add(5);
    assert!(x.alloy_check().is_ok());
}
