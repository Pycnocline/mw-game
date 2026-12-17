//! Landmarks around the navigable bay.
use super::{coast::pine, Model, FRAME, GOLD, INK, SILVER, TEAL, WHITE};

const VERMILION: u32 = 0xe54428;

pub(super) fn harbor(m: &mut Model) {
    let mut isle = Model {
        out: m.out,
        origin: [-11., 0., -20.5],
        scale: 1.,
    };
    breakwater(&mut isle);
    beacon(&mut isle);
    let mut boat = Model {
        out: m.out,
        origin: [5.2, -1.08, -26.5],
        scale: 1.,
    };
    sailboat(&mut boat);
    // Railings sit beyond the editable edge, leaving open views of the water.
    for x in [-8.5, 5.5] {
        for i in 0..=3 {
            let u = x + i as f32;
            m.add([u, -0.33, -8.1], [0.105, 2.16, 0.105], FRAME);
            m.add([u, 0.75, -8.1], [0.14, 0.09, 0.14], 0xffe384);
        }
        m.add([x + 1.5, 0.65, -8.1], [3.04, 0.075, 0.08], GOLD);
        m.add([x + 1.5, 0.3, -8.1], [3.04, 0.055, 0.068], 0xffd468);
    }
}

fn breakwater(m: &mut Model) {
    for i in -5..=5 {
        for j in -4..=4 {
            let x = i as f32;
            let z = j as f32;
            let d = (x * 0.8).hypot(z);
            let t = (i * 23_i32 + j * 11).rem_euclid(5);
            if d > 3.48 + 0.2 * t as f32 {
                continue;
            }
            let top = if d <= 2. {
                1.
            } else {
                (2.65 - d + 0.15 * t as f32).floor()
            };
            let rock = [0x738999, 0x6d7f87, 0x93a2a3, 0x7d8d95, 0x647986][t as usize];
            m.add([x, (top - 4.) * 0.5, z], [1., top + 4., 1.], rock);
            let tint = if top >= 0. { 0x96bc59 } else { 0xddc493 };
            m.add([x, top + 0.1, z], [1., 0.2, 1.], tint);
        }
    }
    pine(m, [-3., 0.2, 1.], 1.06, 0);
    pine(m, [-3.9, -0.8, 0.], 0.87, 1);
    pine(m, [2.7, 0.2, -1.3], 0.79, 1);
    // Timber landing stage on the leeward shore.
    for i in 0..14 {
        let x = 1.8 + i as f32 * 0.32;
        let tint = if i % 2 == 0 { 0xae6e3b } else { 0xc78750 };
        m.add([x, 0.15, 3.], [0.31, 0.19, 1.45], tint);
    }
    for x in [3.2, 4.5, 5.8] {
        for z in [2.4, 3.6] {
            m.add([x, -0.65, z], [0.18, 2.16, 0.18], 0x694735);
            m.add([x, 0.46, z], [0.22, 0.1, 0.22], WHITE);
        }
    }
}

fn beacon(m: &mut Model) {
    m.add([0., 1.31, 0.], [2.51, 0.22, 2.51], FRAME);
    for (i, w) in [2.26, 2.14, 1.98, 1.86, 1.74, 1.62, 1.5, 1.42]
        .into_iter()
        .enumerate()
    {
        let y = 1.72 + i as f32 * 0.6;
        let color = if (2..5).contains(&i) {
            VERMILION
        } else {
            WHITE
        };
        m.add([0., y, 0.], [w, 0.6, w], color);
        if i == 3 || i == 6 {
            m.add([0., y, w * 0.5], [0.34, 0.54, 0.08], FRAME);
            m.lit([0., y, w * 0.5 + 0.05], [0.19, 0.41, 0.04], 0xffcf67, 0.84);
        }
    }
    m.add([0., 2., 1.12], [0.68, 1.18, 0.13], INK);
    m.add([0., 2., 1.2], [0.49, 1.06, 0.06], 0x346a76);
    m.add([0., 2.6, 1.16], [0.9, 0.1, 0.64], FRAME);
    m.add([0., 6.29, 0.], [2.5, 0.2, 2.5], FRAME);
    m.add([0., 6.44, 0.], [1.53, 0.16, 1.53], INK);
    m.lit([0., 6.94, 0.], [1.22, 0.91, 1.22], 0xffd358, 0.92);
    m.lit([0., 6.97, 0.], [1.26, 0.34, 1.26], 0xfff2b9, 1.);
    for side in [-1., 1.] {
        m.add([1.16 * side, 6.9, 0.], [0.07, 0.07, 2.35], INK);
        m.add([0., 6.9, 1.16 * side], [2.35, 0.07, 0.07], INK);
        for i in [-1., 1.] {
            m.add([0.64 * side, 6.96, 0.64 * i], [0.14, 1.08, 0.14], FRAME);
            m.add([1.16 * side, 6.62, 1.16 * i], [0.09, 0.56, 0.09], INK);
        }
    }
    m.add([0., 7.43, 0.], [1.99, 0.17, 1.99], INK);
    m.add([0., 7.6, 0.], [1.93, 0.24, 1.93], VERMILION);
    m.add([0., 7.8, 0.], [1.39, 0.21, 1.39], VERMILION);
    m.add([0., 7.99, 0.], [0.79, 0.2, 0.79], VERMILION);
    m.add([0., 8.49, 0.], [0.085, 0.87, 0.085], INK);
    m.add([0.4, 8.72, 0.], [0.79, 0.36, 0.08], VERMILION);
    m.add([0.94, 8.62, 0.02], [0.36, 0.25, 0.08], VERMILION);
}

fn sailboat(m: &mut Model) {
    m.add([0., 0., 0.], [3.3, 0.46, 1.18], INK);
    m.add([0., 0.24, 0.], [3.73, 0.24, 1.29], TEAL);
    m.add([0., 0.42, 0.], [4.15, 0.18, 1.4], WHITE);
    m.add([0., 0.52, 0.], [3.96, 0.1, 1.18], 0xae673d);
    m.add([-0.9, 0.76, 0.], [1.17, 0.4, 0.87], SILVER);
    m.add([-0.9, 0.8, 0.], [0.98, 0.16, 0.9], FRAME);
    m.add([0., 2.49, 0.], [0.11, 4., 0.11], 0x673d28);
    m.add([0.79, 4.3, 0.], [0.82, 0.26, 0.08], VERMILION);
    m.add([0.23, 4.34, 0.], [0.42, 0.33, 0.08], VERMILION);
    for i in 0..10 {
        let y = 1.2 + i as f32 * 0.29;
        let w = (10 - i) as f32 * 0.17;
        m.add([w * 0.5 + 0.09, y, 0.], [w, 0.29, 0.16], WHITE);
        if i < 8 {
            let w = (8 - i) as f32 * 0.21;
            let color = if (1..=2).contains(&i) {
                VERMILION
            } else {
                0xffebc4
            };
            m.add([-w * 0.5 - 0.12, y, 0.], [w, 0.29, 0.16], color);
        }
    }
    m.add([0.96, 1.08, 0.], [1.9, 0.11, 0.2], FRAME);
}
