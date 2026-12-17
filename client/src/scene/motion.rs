//! All workpiece positions follow production time, including while paused.
//! The unladen generator fan and its indicator alone use the frame clock.
use super::{Block, Cell, Model, Value, FRAME, GOLD, INK, MINT, RED, SILVER, STEEL, TEAL, WHITE};
use std::f32::consts::{PI, TAU};

pub(super) fn animate(m: &mut Model, block: Block, view: &Value, power: bool, seconds: f32) {
    let count = |name: &str| view[name].as_u64().unwrap_or_default();
    let links = count("links");
    match block {
        Block::Generator => generator(m, power, seconds),
        Block::Press => {
            let progress = count("press_progress_ms") as f32 / 10_000.;
            press(m, links & 1 != 0, count("pressing") > 0, progress);
        }
        Block::Assembler => {
            let progress = count("assembly_progress_ms") as f32 / 12_000.;
            assembler(m, links & 2 != 0, count("assembling") > 0, progress);
        }
        Block::Warehouse => {
            let color = if count("stock") > 0 { MINT } else { GOLD };
            m.lit([16., 16., 30.6], [5., 1.5, 0.8], color, 0.72);
        }
        _ => unreachable!(),
    }
}

fn status(on: bool) -> u32 {
    if on {
        MINT
    } else {
        RED
    }
}

fn generator(m: &mut Model, on: bool, seconds: f32) {
    let spin = if on { seconds * 3.2 } else { 0. };
    for i in 0..5 {
        for (j, color) in [WHITE, 0xffdc69, GOLD].into_iter().enumerate() {
            let j = j as f32;
            let angle = spin + i as f32 * TAU / 5. + j * 0.19;
            let r = 2.1 + j * 1.95;
            let center = [
                13. + angle.cos() * r,
                14. + angle.sin() * r,
                29.1 - j * 0.14,
            ];
            m.add(center, [2.5, 2.5, 1.1], color);
        }
    }
    m.lit([26.5, 19., 28.4], [3., 2., 0.7], status(on), 0.85);
    for i in 0..3 {
        let green = on && (i < 2 || (seconds * 4.).sin() > -0.35);
        let pos = [26.5, 11. + i as f32 * 1.7, 28.3];
        if green {
            m.lit(pos, [2.5, 1., 0.8], 0xb2fc91, 0.68);
        } else {
            m.add(pos, [2.5, 1., 0.8], STEEL);
        }
    }
}

fn press(m: &mut Model, powered: bool, loaded: bool, phase: f32) {
    let travel = 8. * (phase * PI).sin().powi(4);
    m.add(
        [16., 22. - travel * 0.5, 17.],
        [5., 4. + travel, 5.],
        SILVER,
    );
    m.add([16., 20. - travel, 17.], [13., 3., 12.], FRAME);
    m.add([16., 18.5 - travel, 17.], [12., 1.6, 11.], SILVER);
    m.add([16., 20. - travel, 23.], [9., 1.4, 0.5], GOLD);
    if loaded {
        m.add([16., 9., 17.], [9., 1.2, 8.], 0xeb8b4c);
    }
    m.lit([25.5, 25.5, 30.1], [4., 1.7, 0.8], status(powered), 0.85);
}

fn assembler(m: &mut Model, powered: bool, loaded: bool, phase: f32) {
    let stroke = (phase * TAU).cos();
    let x = 16. - 6.2 * stroke;
    let reach = 6. * stroke.powi(6);
    m.add([x, 26., 16.], [7., 6.7, 9.], TEAL);
    m.add([x, 26., 20.8], [4., 4., 1.2], INK);
    m.lit([x, 26., 21.6], [2., 2., 1.], status(powered), 0.85);
    m.add([x, 21. - reach * 0.5, 17.], [2.5, 4. + reach, 3.], SILVER);
    m.add([x, 19. - reach, 17.], [6.5, 2.6, 5.], GOLD);
    for side in [-1., 1.] {
        m.add([x + side * 2.5, 17.3 - reach, 17.], [1.4, 2.8, 4.], INK);
    }
    if loaded {
        m.add([x, 10.3, 17.], [4.2, 1.3, 4.2], 0xdf8742);
        m.add([x, 11., 17.], [2., 1., 2.], WHITE);
    }
    for i in 0..6 {
        let pos = [7.5 + i as f32 * 2.6, 6.5, 30.3];
        if phase * 6. > i as f32 {
            m.lit(pos, [2., 1.6, 0.7], MINT, 0.82);
        } else {
            m.add(pos, [2., 1.6, 0.7], STEEL);
        }
    }
}

pub(super) fn parcels(m: &mut Model, path: &[Cell], view: &Value) {
    let Some(goods) = view["transit_progress_ms"].as_array() else {
        return;
    };
    if path.len() < 2 {
        return;
    }
    for item in goods {
        let phase = (item.as_u64().unwrap_or_default() as f32 / 15_000.).min(1.);
        let p = phase * (path.len() - 1) as f32;
        let i = (p as usize).min(path.len() - 2);
        let a = path[i];
        let b = path[i + 1];
        let [x, y, z] =
            std::array::from_fn(|j| a[j] as f32 + 0.5 + (b[j] - a[j]) as f32 * (p - i as f32));
        if a[1] == b[1] {
            m.add([x, y + 0.235, z], [0.18, 0.074, 0.19], FRAME);
            m.lit([x, y + 0.29, z], [0.155, 0.052, 0.17], 0xffc645, 0.65);
        } else {
            m.add([x, y, z + 0.235], [0.18, 0.19, 0.074], FRAME);
            m.lit([x, y, z + 0.29], [0.155, 0.17, 0.052], 0xffc645, 0.65);
        }
    }
}
