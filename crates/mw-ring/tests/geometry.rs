//! 环面换算的几何性质。
use mw_ring::{Flat, RingShape, Zone};

fn samples(ring: &RingShape) -> impl Iterator<Item = Flat> + '_ {
    (0..96).flat_map(move |i| {
        (0..160).flat_map(move |j| {
            [-3.0, 0.0, 1.62, 6.0, 15.9].map(|h| Flat {
                u: f64::from(i) * f64::from(ring.along()) / 96.0 + 0.013,
                h,
                s: f64::from(j) * f64::from(ring.around()) / 160.0 + 0.007,
            })
        })
    })
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[test]
fn world_and_back_returns_the_same_point() {
    let ring = RingShape::legacy();
    for p in samples(&ring) {
        let d = ring.delta(p, ring.to_flat(ring.to_world(p)));
        assert!(d.u.abs() + d.h.abs() + d.s.abs() < 1e-9, "{p:?} 偏了 {d:?}");
    }
}

/// 方向与拉伸对照换算本身的数值导数，不与公式自证。
#[test]
fn frame_and_stretch_match_the_slope_of_the_map() {
    let ring = RingShape::legacy();
    let e = 1e-5;
    for p in samples(&ring) {
        let slope =
            |a: Flat, b: Flat| sub(ring.to_world(b), ring.to_world(a)).map(|v| v / (2.0 * e));
        let du = slope(Flat { u: p.u - e, ..p }, Flat { u: p.u + e, ..p });
        let dh = slope(Flat { h: p.h - e, ..p }, Flat { h: p.h + e, ..p });
        let ds = slope(Flat { s: p.s - e, ..p }, Flat { s: p.s + e, ..p });
        let (f, k) = (ring.frame(p.u, p.s), ring.stretch(p.h, p.s));
        for (got, dir, scale) in [
            (du, f.along, k.along),
            (dh, f.up, 1.0),
            (ds, f.around, k.around),
        ] {
            let miss = sub(got, dir.map(|v| v * scale));
            assert!(dot(miss, miss).sqrt() < 1e-6, "{p:?} 差 {miss:?}");
        }
    }
}

#[test]
fn frame_is_right_handed_and_square() {
    let ring = RingShape::legacy();
    for p in samples(&ring) {
        let f = ring.frame(p.u, p.s);
        let (a, b) = (f.along, f.up);
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        assert!((dot(cross, f.around) - 1.0).abs() < 1e-12);
        assert!(dot(a, b).abs() < 1e-12);
    }
}

/// 走过每一处接缝，位置和朝上方向都不能跳。
#[test]
fn seams_are_continuous() {
    let ring = RingShape::legacy();
    let (deck, half) = (ring.deck_width(), f64::from(ring.around()) / 2.0);
    let e = 1e-7;
    for s in [0.0, deck, half, half + deck, 2.0 * half] {
        let (a, b) = (
            Flat {
                u: 7.0,
                h: 2.0,
                s: s - e,
            },
            Flat {
                u: 7.0,
                h: 2.0,
                s: s + e,
            },
        );
        assert!(ring.distance(a, b) < 1e-6, "s = {s} 处断开");
        let turn = dot(ring.frame(7.0, s - e).up, ring.frame(7.0, s + e).up);
        assert!(turn > 1.0 - 1e-9, "s = {s} 处朝上方向跳变");
    }
    let turn = f64::from(ring.along());
    let (a, b) = (
        Flat {
            u: -e,
            h: 2.0,
            s: 3.0,
        },
        Flat {
            u: turn + e,
            h: 2.0,
            s: 3.0,
        },
    );
    assert!(ring.distance(a, b) < 1e-6);
}

/// 尺寸由旧版 480 格周长、80 格截面、6 格圆角手算得出；标准轨道环为 4096 格。
#[test]
fn standard_ring_has_the_agreed_size() {
    let legacy = RingShape::legacy();
    assert_eq!(RingShape::new(480, 80, 6.0), Ok(legacy));
    assert!((legacy.radius() - 76.394).abs() < 1e-3);
    assert!((legacy.deck_width() - 21.150).abs() < 1e-3);
    let inner = legacy.to_world(Flat {
        u: 0.0,
        h: 0.0,
        s: legacy.deck_width() / 2.0,
    });
    assert!(inner[0].abs() < 1e-9 && (inner[1] + 70.394).abs() < 1e-3 && inner[2].abs() < 1e-9);
    let outer = legacy.to_world(Flat {
        u: 0.0,
        h: 0.0,
        s: 40.0 + legacy.deck_width() / 2.0,
    });
    assert!((outer[1] + 82.394).abs() < 1e-3 && outer[2].abs() < 1e-9);
    assert_eq!(legacy.frame(0.0, 5.0).up, [0.0, 1.0, 0.0]);
    assert_eq!(
        (legacy.zone(5.0), legacy.zone(30.0), legacy.zone(45.0)),
        (Zone::Inner, Zone::Rim, Zone::Outer)
    );
    let std_ring = RingShape::standard();
    assert_eq!(RingShape::new(4096, 80, 6.0), Ok(std_ring));
    assert!((std_ring.inner_deck_radius() - 645.899).abs() < 1e-3);
    assert_eq!(std_ring.inner_build_height_limit(), 32);
}
