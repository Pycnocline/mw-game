//! 占位合成器的八种材质音色配方：草、土、沙、木、金属、玻璃、水与石头。

use crate::synth_dsp::{add_bubble, add_grains, add_modal, add_tone, finish, len_of, Rng};

pub(crate) fn surface_sound(action: &str, surface: &str, rng: &mut Rng) -> Vec<f32> {
    let secs = match action {
        "break" => 0.30,
        "place" => 0.16,
        "dig" => 0.19,
        _ => 0.17,
    };
    let mut out = vec![0.0f32; len_of(secs)];
    match surface {
        "grass" => grass(&mut out, action, rng),
        "dirt" => dirt(&mut out, action, rng),
        "sand" => sand(&mut out, action, rng),
        "wood" => wood(&mut out, action, rng),
        "metal" => metal(&mut out, action, rng),
        "glass" => glass(&mut out, action, rng),
        "water" => water(&mut out, action, rng),
        _ => stone(&mut out, action, rng),
    }
    let peak = if action == "break" { 0.55 } else { 0.42 };
    finish(&mut out, 0.002, 0.04, peak);
    out
}

fn grass(out: &mut [f32], action: &str, rng: &mut Rng) {
    let is_place = action == "place";
    let is_break = action == "break";
    let (f0, f1) = if is_place {
        (125.0, 205.0)
    } else {
        (102.0, 60.0)
    };
    add_tone(out, 0, 0.35, f0, f1, 0.04, 0.12);
    if is_break || action == "dig" {
        add_tone(out, len_of(0.01), 0.28, 280.0, 440.0, 0.036, 0.14);
    }
    let count = if is_break { 22 } else { 14 };
    add_grains(out, count, 11.0, 24.0, 1050.0, 3400.0, 0.65, rng);
}

fn dirt(out: &mut [f32], action: &str, rng: &mut Rng) {
    let is_place = action == "place";
    let (f0, f1) = if is_place {
        (115.0, 188.0)
    } else {
        (148.0, 68.0)
    };
    add_tone(out, 0, 0.55, f0, f1, 0.052, 0.2);
    let count = if action == "break" { 20 } else { 11 };
    add_grains(out, count, 11.0, 25.0, 260.0, 1450.0, 0.85, rng);
}

fn sand(out: &mut [f32], action: &str, rng: &mut Rng) {
    add_tone(out, 0, 0.28, 118.0, 74.0, 0.04, 0.08);
    let count = if action == "break" { 46 } else { 32 };
    add_grains(out, count, 6.0, 14.0, 1200.0, 3800.0, 0.55, rng);
}

fn wood(out: &mut [f32], action: &str, rng: &mut Rng) {
    let f0 = rng.range(240.0, 360.0) * if action == "dig" { 1.15 } else { 1.0 };
    add_modal(
        out,
        0,
        0.75,
        &[f0, f0 * 2.52, f0 * 4.45],
        &[1.0, 0.42, 0.16],
        &[0.068, 0.036, 0.018],
        0.0,
        0.08,
    );
    if action == "break" {
        let f2 = f0 * 1.42;
        add_modal(
            out,
            len_of(0.04),
            0.52,
            &[f2, f2 * 2.52],
            &[1.0, 0.36],
            &[0.065, 0.03],
            0.0,
            0.07,
        );
    }
}

fn metal(out: &mut [f32], action: &str, rng: &mut Rng) {
    let f0 = if action == "dig" {
        rng.range(760.0, 920.0)
    } else {
        rng.range(540.0, 660.0)
    };
    let tail = match action {
        "break" => 0.22,
        "dig" => 0.15,
        _ => 0.09,
    };
    add_modal(
        out,
        0,
        0.7,
        &[f0, f0 * 1.59, f0 * 2.38, f0 * 3.16],
        &[1.0, 0.62, 0.4, 0.22],
        &[tail, tail * 0.72, tail * 0.5, tail * 0.32],
        0.005,
        0.03,
    );
    add_tone(out, 0, 0.28, 200.0, 118.0, 0.04, 0.18);
    if action == "break" {
        add_modal(
            out,
            len_of(0.045),
            0.42,
            &[f0 * 1.42, f0 * 2.26],
            &[1.0, 0.45],
            &[0.11, 0.06],
            0.005,
            0.0,
        );
    }
}

fn glass(out: &mut [f32], action: &str, rng: &mut Rng) {
    let f0 = rng.range(1400.0, 1900.0);
    add_modal(
        out,
        0,
        0.65,
        &[f0, f0 * 2.31, f0 * 3.74],
        &[1.0, 0.45, 0.16],
        &[0.12, 0.07, 0.04],
        0.004,
        0.0,
    );
    if action == "break" {
        for i in 0..5 {
            let sf = rng.range(1900.0, 3900.0);
            let off = len_of(0.02 + i as f32 * 0.032);
            add_modal(
                out,
                off,
                0.32,
                &[sf, sf * 1.76],
                &[1.0, 0.3],
                &[0.09, 0.04],
                0.004,
                0.0,
            );
        }
    }
}

fn water(out: &mut [f32], action: &str, rng: &mut Rng) {
    let n_bub = if action == "break" { 5 } else { 3 };
    for i in 0..n_bub {
        let off = len_of(i as f32 * 0.038);
        add_bubble(out, off, 0.55, rng.range(360.0, 740.0), 10.5, 0.032);
    }
    add_grains(out, 10, 12.0, 26.0, 400.0, 1900.0, 0.45, rng);
}

fn stone(out: &mut [f32], action: &str, rng: &mut Rng) {
    let f0 = rng.range(390.0, 520.0);
    add_modal(
        out,
        0,
        0.72,
        &[f0, f0 * 1.48, f0 * 2.15, f0 * 2.91],
        &[1.0, 0.65, 0.4, 0.22],
        &[0.045, 0.032, 0.022, 0.015],
        0.0,
        0.06,
    );
    if action == "break" {
        for i in 0..3 {
            let pf = rng.range(640.0, 1280.0);
            let off = len_of(0.04 + i as f32 * 0.045);
            add_modal(
                out,
                off,
                0.38,
                &[pf, pf * 1.54],
                &[1.0, 0.5],
                &[0.025, 0.014],
                0.0,
                0.04,
            );
        }
    }
}
