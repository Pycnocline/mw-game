//! Non-editable scenery. Terrain is built once, independently of the map.
use super::Model;

const STONE: [u32; 5] = [0x768b97, 0x88969d, 0x93a2a5, 0x728391, 0x9da29c];
const MEADOW: [u32; 4] = [0x91ba54, 0x7bb567, 0x9ec758, 0x73a957];

struct Seed(u32);
impl Seed {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.
    }
    fn choose(&mut self, items: &[u32]) -> u32 {
        items[(self.next() * items.len() as f32) as usize]
    }
}

pub(super) fn bay(m: &mut Model) {
    // Keep the editable region dry when the player digs down to bedrock.
    for (x, z, w, d) in [
        (0., -54., 200., 92.),
        (0., 54.5, 200., 91.),
        (-55., 0.5, 90., 17.),
        (55., 0.5, 90., 17.),
    ] {
        m.lit([x, -1.155, z], [w, 0.15, d], 0x259fb6, -1.);
    }
    m.add([0., -4., 0.5], [20., 2., 17.], 0x647282);
    mountains(m);
    headlands(m);
    beach(m);
    clouds(m);
}

pub(super) fn pine(m: &mut Model, base: [f32; 3], size: f32, variant: usize) {
    let [x, y, z] = base;
    let colors = [
        [0x175c55, 0x237662, 0x409569, 0x7abd5a],
        [0x204e42, 0x3a704c, 0x588e4a, 0x89b550],
        [0x124858, 0x20665e, 0x338169, 0x56a477],
        [0xbc5129, 0xea8036, 0xffaf38, 0xffd05a],
    ][variant];
    m.add(
        [x, y + size * 0.7, z],
        [0.27 * size, 1.4 * size, 0.27 * size],
        0x724630,
    );
    for (i, tint) in colors.into_iter().enumerate() {
        let w = (1.61 - i as f32 * 0.38) * size;
        let h = (1.06 + i as f32 * 0.56) * size;
        m.add([x, y + h, z], [w, 0.62 * size, w], tint);
    }
}

fn mountains(m: &mut Model) {
    let mut rng = Seed(82_939);
    let summits = [
        (-36., -21., 13., 16.),
        (-26., -38., 9., 13.),
        (-12., -50., 6., 16.),
        (5., -51., 14., 20.),
        (16., -44., 10., 17.),
        (28., -28., 9., 12.),
        (-31., 20., 13., 19.),
        (23., 35., 14., 18.),
        (38., 8., 11., 17.),
        (-8., 48., 8., 16.),
    ];
    for i in -22..=22 {
        for j in -22..=22 {
            let x = i as f32 * 2.75;
            let z = j as f32 * 2.75;
            let peak = summits
                .iter()
                .map(|&(a, b, h, r)| h - (x - a).hypot(z - b) * h / r)
                .fold(-4., f32::max);
            let detail = (i as f32 * 0.94 + j as f32).sin() + rng.next() * 2.1 - 1.;
            let h = (peak + detail).floor();
            if h < -1. || x.hypot(z) < 16. {
                continue;
            }
            let snow = h > 7. + rng.next() * 2.;
            let green = !snow && h <= 6.;
            let cap = if snow {
                0xf2f7f6
            } else if green {
                rng.choose(&MEADOW)
            } else {
                rng.choose(&STONE)
            };
            let depth = if snow { 0.92 } else { 0.32 };
            let y = h - depth;
            m.add(
                [x, (y - 5.) * 0.5, z],
                [2.75, y + 5., 2.75],
                rng.choose(&STONE),
            );
            m.add([x, h - depth * 0.5, z], [2.75, depth, 2.75], cap);
            if green && h >= 0. && rng.next() > 0.32 && x.hypot(z) < 48. {
                let scale = 0.66 + rng.next() * 0.88;
                let variant = (rng.next() * 3.) as usize;
                let pos = [x + rng.next() - 0.5, h, z + rng.next() - 0.5];
                pine(m, pos, scale, variant);
            }
        }
    }
}

fn headlands(m: &mut Model) {
    let mut rng = Seed(751);
    for (x, z) in [(16., -16.), (19., -5.), (-22., 4.), (0., 20.), (-20., -15.)] {
        for i in -4..=4 {
            for j in -4..=4 {
                let a = i as f32;
                let b = j as f32;
                let d = a.hypot(b);
                if d > 3. + rng.next() {
                    continue;
                }
                let h = (1.6 - d * 0.77 + rng.next() * 1.18).floor();
                if h < -1. {
                    continue;
                }
                let u = x + a;
                let v = z + b;
                m.add([u, (h - 5.) * 0.5, v], [1., h + 5., 1.], rng.choose(&STONE));
                m.add([u, h + 0.1, v], [1., 0.2, 1.], rng.choose(&MEADOW));
                if rng.next() > 0.85 && h >= 0. {
                    let scale = 0.65 + rng.next() * 1.1;
                    pine(m, [u, h + 0.2, v], scale, (rng.next() * 3.1) as usize);
                }
            }
        }
    }
}

fn beach(m: &mut Model) {
    let mut rng = Seed(4127);
    for i in -14..14 {
        for j in -11..13 {
            if (-10..10).contains(&i) && (-8..9).contains(&j) {
                continue;
            }
            let x = i as f32 + 0.5;
            let z = j as f32 + 0.5;
            if z < -8. && x.abs() < 8. {
                continue;
            }
            let dx = (x.abs() - 10.).max(0.);
            let dz = ((z - 0.5).abs() - 8.5).max(0.);
            let d = dx.hypot(dz);
            let h = (0.55 - d * 0.85 + rng.next() * 0.65).floor();
            if h < -1. {
                continue;
            }
            m.add(
                [x, (h - 5.2) * 0.5, z],
                [1., h + 4.8, 1.],
                rng.choose(&STONE),
            );
            m.add([x, h - 0.1, z], [1., 0.2, 1.], rng.choose(&MEADOW));
            if d >= 1.5 && rng.next() > 0.78 {
                let variant = (rng.next() * 3.5) as usize;
                pine(m, [x, h, z], 0.84 + rng.next() * 0.95, variant);
            }
        }
    }
    pine(m, [-11.6, -1., -7.5], 1.92, 2);
    pine(m, [11.5, -1., -5.5], 1.82, 1);
}

fn clouds(m: &mut Model) {
    let mut rng = Seed(700);
    for i in 0..36 {
        let angle = i as f32 * std::f32::consts::TAU / 36.;
        let r = 39. + rng.next() * 36.;
        let base = 15. + rng.next() * 10.;
        let x = angle.sin() * r;
        let z = angle.cos() * r;
        for j in 0..4 {
            let center = [
                x + 2.9 * j as f32,
                base + rng.next() * 1.9,
                z + rng.next() * 2.,
            ];
            let size = [
                3.8 + rng.next() * 5.,
                0.7 + rng.next() * 1.3,
                3. + rng.next() * 3.,
            ];
            m.lit(center, size, 0xfffcf4, 0.87);
        }
    }
}
