//! 占位音：资源包没有对应文件时现场合成。确定性：同一个音效名永远合成同一段。
//!
//! 采用与默认资源包一致的材质物理建模思路（模态共振、滑音体声、水泡、微颗粒云），
//! 避免刺耳白噪声与单调电子音。

pub use crate::synth_dsp::RATE;
use crate::synth_dsp::{add_bubble, add_grains, add_modal, add_tone, finish, len_of, Biquad, Rng};
use crate::synth_surface::surface_sound;
use crate::synth_turbine::turbine;
pub use crate::synth_turbine::TURBINE_STEP_S;
use std::f32::consts::TAU;

/// 一段单声道音频，浮点采样，-1..=1。
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub rate: u32,
    pub samples: Vec<f32>,
}

fn seed_of(key: &str) -> u32 {
    key.bytes().fold(2_166_136_261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    }) | 1
}

/// 由音效名合成占位音：材质决定物理音色，事件决定长度和形状。
pub fn placeholder(key: &str) -> Clip {
    placeholder_variant(key, 0)
}

/// 同一个音效名的第 `variant` 个变体：种子不同，听起来不单调。
pub fn placeholder_variant(key: &str, variant: u32) -> Clip {
    let mut rng = Rng::new(seed_of(key).wrapping_add(variant.wrapping_mul(0x9E37_79B9)));
    let (head, tail) = key.split_once('.').unwrap_or((key, ""));
    let samples = match head {
        "horn" => horn(),
        "turbine" => turbine(seed_of("turbine")),
        "bell" => bell(),
        "rain" => rain(&mut rng),
        "thunder" => thunder(&mut rng),
        "land" => land(&mut rng),
        "splash" => splash(&mut rng),
        "splash_out" => splash_out(&mut rng),
        "swim" => swim(&mut rng),
        "hurt" => hurt(&mut rng),
        "drown" => drown(&mut rng),
        "death" => death(),
        "eat" => eat(&mut rng),
        "click" => click(),
        "step" | "dig" | "break" | "place" => surface_sound(head, tail, &mut rng),
        _ => click(),
    };
    Clip {
        rate: RATE,
        samples,
    }
}

fn land(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.22)];
    add_tone(&mut out, 0, 0.72, 140.0, 52.0, 0.068, 0.2);
    add_grains(&mut out, 8, 12.0, 22.0, 220.0, 920.0, 0.55, rng);
    finish(&mut out, 0.003, 0.05, 0.52);
    out
}

fn splash(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.36)];
    add_tone(&mut out, 0, 0.52, 180.0, 68.0, 0.072, 0.16);
    for i in 0..7 {
        let off = len_of(0.015 + i as f32 * 0.032);
        add_bubble(&mut out, off, 0.48, rng.range(340.0, 780.0), 10.5, 0.034);
    }
    add_grains(&mut out, 22, 12.0, 26.0, 340.0, 2200.0, 0.55, rng);
    finish(&mut out, 0.004, 0.08, 0.52);
    out
}

fn splash_out(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.30)];
    for i in 0..6 {
        let off = len_of(0.01 + i as f32 * 0.028);
        add_bubble(&mut out, off, 0.46, rng.range(420.0, 960.0), 11.5, 0.028);
    }
    add_grains(&mut out, 16, 10.0, 20.0, 480.0, 2400.0, 0.45, rng);
    finish(&mut out, 0.003, 0.07, 0.48);
    out
}

fn swim(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.26)];
    for i in 0..4 {
        let off = len_of(0.01 + i as f32 * 0.045);
        add_bubble(&mut out, off, 0.36, rng.range(240.0, 560.0), 9.5, 0.035);
    }
    add_grains(&mut out, 12, 12.0, 22.0, 280.0, 1400.0, 0.36, rng);
    finish(&mut out, 0.012, 0.09, 0.38);
    out
}

fn drown(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.34)];
    add_tone(
        &mut out,
        0,
        0.58,
        rng.range(260.0, 300.0),
        105.0,
        0.13,
        0.22,
    );
    for i in 0..5 {
        let off = len_of(0.02 + i as f32 * 0.045);
        add_bubble(&mut out, off, 0.50, rng.range(220.0, 520.0), 10.0, 0.04);
    }
    finish(&mut out, 0.005, 0.07, 0.54);
    out
}

fn hurt(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.21)];
    add_tone(
        &mut out,
        0,
        0.65,
        rng.range(340.0, 370.0),
        150.0,
        0.088,
        0.2,
    );
    add_tone(&mut out, 0, 0.48, 165.0, 88.0, 0.052, 0.16);
    finish(&mut out, 0.003, 0.045, 0.52);
    out
}

fn death() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.86)];
    for (f, delay, decay) in [(392.0, 0.0, 0.14), (329.6, 0.20, 0.16), (220.0, 0.42, 0.24)] {
        add_tone(&mut out, len_of(delay), 0.55, f, f * 0.94, decay, 0.18);
    }
    finish(&mut out, 0.006, 0.12, 0.5);
    out
}

fn eat(rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.38)];
    for (i, delay) in [0.0f32, 0.13, 0.255].into_iter().enumerate() {
        let off = len_of(delay);
        let end = (off + len_of(0.11)).min(out.len());
        add_grains(&mut out[off..end], 12, 6.0, 14.0, 950.0, 3200.0, 0.72, rng);
        add_tone(
            &mut out,
            off,
            0.36 - i as f32 * 0.04,
            245.0,
            168.0,
            0.036,
            0.14,
        );
    }
    finish(&mut out, 0.003, 0.04, 0.45);
    out
}

fn click() -> Vec<f32> {
    let mut out = vec![0.0f32; len_of(0.056)];
    add_tone(&mut out, 0, 0.7, 580.0, 930.0, 0.022, 0.14);
    finish(&mut out, 0.001, 0.018, 0.38);
    out
}

fn rain(rng: &mut Rng) -> Vec<f32> {
    let n = len_of(0.5);
    let mut bp = Biquad::bandpass(1350.0, 0.8);
    let mut out: Vec<f32> = (0..n).map(|_| bp.step(rng.noise()) * 0.42).collect();
    add_grains(&mut out, 36, 6.0, 16.0, 850.0, 2900.0, 0.5, rng);
    finish(&mut out, 0.04, 0.04, 0.26);
    out
}

fn thunder(rng: &mut Rng) -> Vec<f32> {
    let n = len_of(1.8);
    let mut lp = Biquad::lowpass(210.0, 0.7);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let roll = 0.72 + 0.28 * (t * 17.0).sin();
            lp.step(rng.noise()) * (t * 25.0).min(1.0) * (1.0 - t).powi(2) * roll
        })
        .collect();
    finish(&mut out, 0.02, 0.25, 0.58);
    out
}

/// 温暖的双音工场提示音（C5 → G4），带柔和泛音与轻微颤音。
fn horn() -> Vec<f32> {
    let each = len_of(0.26);
    let gap = len_of(0.03);
    let mut out = vec![0.0f32; each * 2 + gap];
    for (idx, f_hz) in [523.25f32, 392.0].into_iter().enumerate() {
        let mut lp = Biquad::lowpass(1950.0, 0.7);
        let mut phase = 0.0f32;
        let base = idx * (each + gap);
        for i in 0..each {
            let t = i as f32 / RATE as f32;
            let u = i as f32 / each as f32;
            let vib = 1.0 + 0.004 * (TAU * 5.0 * t).sin();
            phase += TAU * f_hz * vib / RATE as f32;
            let raw = phase.sin() + 0.4 * (2.0 * phase).sin() + 0.18 * (3.0 * phase).sin();
            let env = (u * 18.0).min(1.0) * ((1.0 - u) * 14.0).min(1.0);
            out[base + i] = lp.step(raw) * env;
        }
    }
    finish(&mut out, 0.015, 0.03, 0.45);
    out
}

/// 青铜钟声：非谐泛音叠加温和拍频闪烁。
fn bell() -> Vec<f32> {
    const PARTIALS: [(f32, f32, f32); 6] = [
        (0.5, 0.34, 2.2),
        (1.0, 1.0, 1.9),
        (1.19, 0.5, 1.45),
        (2.0, 0.5, 0.9),
        (2.51, 0.24, 0.6),
        (3.01, 0.16, 0.4),
    ];
    let mut out = vec![0.0f32; len_of(3.0)];
    let (freqs, amps, decays): (Vec<_>, Vec<_>, Vec<_>) = (
        PARTIALS.iter().map(|p| 440.0 * p.0).collect(),
        PARTIALS.iter().map(|p| p.1).collect(),
        PARTIALS.iter().map(|p| p.2).collect(),
    );
    add_modal(&mut out, 0, 0.6, &freqs, &amps, &decays, 0.0014, 0.0);
    finish(&mut out, 0.003, 0.35, 0.46);
    out
}

/// 变调：改变播放速度，`pitch` 大于 1 更高更短。简单线性插值。
pub fn repitch(clip: &Clip, pitch: f32) -> Clip {
    let p = pitch.clamp(0.25, 4.0);
    let n = (clip.samples.len() as f32 / p) as usize;
    let samples = (0..n)
        .map(|i| {
            let x = i as f32 * p;
            let i0 = x as usize;
            let f = x - i0 as f32;
            let a = clip.samples.get(i0).copied().unwrap_or(0.0);
            let b = clip.samples.get(i0 + 1).copied().unwrap_or(a);
            a + (b - a) * f
        })
        .collect();
    Clip {
        rate: clip.rate,
        samples,
    }
}
