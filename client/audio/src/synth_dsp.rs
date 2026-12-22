//! 占位合成器的基础声学原语：确定性伪随机、二阶滤波器、模态共振、滑音、水泡与微颗粒云。

use std::f32::consts::{PI, TAU};

/// 占位合成音采样率。
pub const RATE: u32 = 22_050;

/// 确定性 xorshift32 伪随机数发生器。
pub(crate) struct Rng(pub(crate) u32);

impl Rng {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    pub(crate) fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub(crate) fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    pub(crate) fn noise(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub(crate) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// 二阶 biquad 滤波器（带通或低通），避免一阶白噪声的刺耳与单调。
pub(crate) struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    pub(crate) fn bandpass(fc: f32, q: f32) -> Self {
        let w = TAU * fc.clamp(30.0, RATE as f32 * 0.45) / RATE as f32;
        let alpha = w.sin() / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * w.cos()) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    pub(crate) fn lowpass(fc: f32, q: f32) -> Self {
        let w = TAU * fc.clamp(30.0, RATE as f32 * 0.45) / RATE as f32;
        let cos_w = w.cos();
        let alpha = w.sin() / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w) * 0.5) / a0,
            b1: (1.0 - cos_w) / a0,
            b2: ((1.0 - cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    pub(crate) fn step(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

pub(crate) fn len_of(secs: f32) -> usize {
    ((secs * RATE as f32).round() as usize).max(1)
}

/// 叠加多模态阻尼正弦共振器，可带起音弹性滑音与轻微金属失谐。
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_modal(
    out: &mut [f32],
    offset: usize,
    gain: f32,
    freqs: &[f32],
    amps: &[f32],
    decays: &[f32],
    detune: f32,
    bend: f32,
) {
    let mut phase = 0.0f32;
    let end = out.len().saturating_sub(offset);
    for i in 0..end {
        let t = i as f32 / RATE as f32;
        let atk = 1.0 - (-t / 0.0018).exp();
        let shift = if bend != 0.0 {
            1.0 + bend * (-t / 0.018).exp()
        } else {
            1.0
        };
        phase += shift / RATE as f32;
        let mut sum = 0.0f32;
        for ((&f, &a), &d) in freqs.iter().zip(amps).zip(decays) {
            let env = (-t / d.max(0.002)).exp();
            let s = if detune > 0.0 {
                0.62 * (TAU * f * phase).sin() + 0.38 * (TAU * f * (1.0 + detune) * phase).sin()
            } else {
                (TAU * f * phase).sin()
            };
            sum += a * env * s;
        }
        out[offset + i] += sum * atk * gain;
    }
}

/// 叠加连续相位滑音体声（含柔和二次谐波）。
pub(crate) fn add_tone(
    out: &mut [f32],
    offset: usize,
    gain: f32,
    f0: f32,
    f1: f32,
    decay: f32,
    harm2: f32,
) {
    let mut phase = 0.0f32;
    let tau = decay.max(0.003);
    let end = out.len().saturating_sub(offset);
    for i in 0..end {
        let t = i as f32 / RATE as f32;
        let k = 1.0 - (-t / (tau * 0.65)).exp();
        let f = f0 + (f1 - f0) * k;
        phase += TAU * f / RATE as f32;
        let atk = 1.0 - (-t / 0.003).exp();
        let env = atk * (-t / tau).exp();
        let sig = phase.sin() + harm2 * (2.0 * phase).sin() * (-t / (tau * 0.55)).exp();
        out[offset + i] += sig * env * gain;
    }
}

/// 叠加水泡物理滑音 `f(t) = f0 * exp(k * t)`。
pub(crate) fn add_bubble(out: &mut [f32], offset: usize, gain: f32, f0: f32, k: f32, decay: f32) {
    let mut phase = 0.0f32;
    let max_i = out.len().saturating_sub(offset).min(len_of(decay * 4.5));
    for i in 0..max_i {
        let t = i as f32 / RATE as f32;
        let f = (f0 * (k * t).exp()).min(f0 * 3.2);
        phase += TAU * f / RATE as f32;
        let atk = 1.0 - (-t / 0.002).exp();
        let env = atk * (-t / decay.max(0.004)).exp();
        out[offset + i] += phase.sin() * env * gain;
    }
}

/// 叠加微颗粒带通声云，替代生硬白噪声。
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_grains(
    out: &mut [f32],
    count: usize,
    lo_ms: f32,
    hi_ms: f32,
    lo_hz: f32,
    hi_hz: f32,
    gain: f32,
    rng: &mut Rng,
) {
    if out.len() < 16 {
        return;
    }
    let ln_lo = lo_hz.max(40.0).ln();
    let ln_hi = hi_hz.max(lo_hz + 10.0).ln();
    for _ in 0..count {
        let gl = len_of(rng.range(lo_ms, hi_ms) / 1000.0).clamp(12, out.len());
        let max_pos = out.len() - gl;
        let pos = (rng.unit() * rng.unit() * max_pos as f32) as usize;
        let fc = (ln_lo + (ln_hi - ln_lo) * rng.unit()).exp();
        let mut bp = Biquad::bandpass(fc, 2.2);
        let amp = gain * rng.range(0.45, 1.0);
        for j in 0..gl {
            let win = 0.5 - 0.5 * (TAU * j as f32 / gl as f32).cos();
            out[pos + j] += bp.step(rng.noise()) * win * amp;
        }
    }
}

/// 平滑淡入淡出并软限幅，确保所有采样位于 `-0.95..=0.95`。
pub(crate) fn finish(samples: &mut [f32], head_s: f32, tail_s: f32, target_peak: f32) {
    let peak = samples.iter().fold(0.0f32, |m, &v| m.max(v.abs()));
    if peak > 1e-6 {
        let scale = target_peak.min(0.92) / peak;
        for s in samples.iter_mut() {
            *s = (*s * scale * 1.15).tanh() * (1.0 / 1.15f32.tanh()) * target_peak.min(0.92);
        }
    }
    let a = len_of(head_s).min(samples.len());
    for (i, s) in samples.iter_mut().take(a).enumerate() {
        *s *= 0.5 - 0.5 * (PI * i as f32 / a.max(1) as f32).cos();
    }
    let b = len_of(tail_s).min(samples.len());
    let start = samples.len().saturating_sub(b);
    for (i, s) in samples.iter_mut().skip(start).enumerate() {
        let k = 1.0 - i as f32 / b.max(1) as f32;
        *s *= k * k;
    }
}
