//! 汽轮机嗡鸣的占位音：首尾能叠着接上。

use crate::synth_dsp::{Rng, RATE};

/// 汽轮机嗡鸣一段的长度，和两段起点相隔的长度（秒）：差出来的一截前一段淡出、后一段淡入。
const TURBINE_S: f32 = 2.5;
/// 每隔这么久接上下一段，音量不起伏（秒，按原音高）。
pub const TURBINE_STEP_S: f32 = 2.0;

/// 汽轮机：低频嗡鸣加一层气流声。各音在 [`TURBINE_STEP_S`] 里都是整数个周期，叠着接上时对得齐。
pub(crate) fn turbine(seed: u32) -> Vec<f32> {
    const TONES: [(f32, f32); 5] = [
        (50.0, 0.30),
        (100.0, 0.34),
        (150.0, 0.14),
        (300.0, 0.07),
        (437.0, 0.04),
    ];
    let rate = RATE as f32;
    let (n, edge) = ((TURBINE_S * rate) as usize, TURBINE_S - TURBINE_STEP_S);
    let mut noise = Rng::new(seed);
    let mut low = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / rate;
            low += (noise.noise() - low) * 0.12;
            let hum: f32 = TONES
                .iter()
                .map(|(f, loud)| (std::f32::consts::TAU * f * t).sin() * loud)
                .sum();
            let env = (t / edge).min(1.0) * ((TURBINE_S - t) / edge).min(1.0);
            (hum + low * 0.35) * env * 0.6
        })
        .collect()
}
