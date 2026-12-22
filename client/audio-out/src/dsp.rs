//! 播放前对单声道采样做的处理：低通、室内短混响、左右声像。

use mw_audio::Space;

/// 混响的几路回声：`(延迟秒, 音量)`。延迟互不成倍数，避免金属味。
const ECHOES: [(f32, f32); 4] = [(0.029, 0.28), (0.047, 0.21), (0.073, 0.15), (0.109, 0.10)];
/// 混响尾巴的长度（秒）。
const TAIL: f32 = 0.35;
/// 回声的高频比原声暗。
const ECHO_HZ: f32 = 2_500.0;

/// 一阶低通，原地处理。
fn low_pass(samples: &mut [f32], rate: u32, cutoff: f32) {
    let a = 1.0 - (-std::f32::consts::TAU * cutoff / rate as f32).exp();
    let mut low = 0.0;
    for s in samples {
        low += a * (*s - low);
        *s = low;
    }
}

/// 按空间效果处理一段采样。
pub(crate) fn apply(dry: &[f32], rate: u32, space: Space) -> Vec<f32> {
    let mut out = dry.to_vec();
    if let Some(hz) = space.cutoff_hz {
        // 过两遍，闷得明显一些。
        low_pass(&mut out, rate, hz);
        low_pass(&mut out, rate, hz);
    }
    if space.room {
        let mut wet = out.clone();
        low_pass(&mut wet, rate, ECHO_HZ);
        out.resize(out.len() + (TAIL * rate as f32) as usize, 0.0);
        for (delay, gain) in ECHOES {
            let shift = (delay * rate as f32) as usize;
            // 每路回声再反复一次，尾巴衰减得更自然。
            for (pass, g) in [(1, gain), (3, gain * gain)] {
                for (o, w) in out.iter_mut().skip(shift * pass).zip(&wet) {
                    *o += w * g;
                }
            }
        }
    }
    out
}

/// 等功率声像：居中时左右都等于 `volume`。
pub(crate) fn stereo(volume: f32, pan: f32) -> [f32; 2] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    let k = volume * std::f32::consts::SQRT_2;
    [k * angle.cos(), k * angle.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn energy(x: &[f32]) -> f32 {
        x.iter().map(|s| s * s).sum()
    }

    #[test]
    fn muffling_removes_highs_and_room_adds_a_tail() {
        let buzz: Vec<f32> = (0..4410)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let muffled = Space {
            cutoff_hz: Some(800.0),
            ..Space::default()
        };
        assert!(energy(&apply(&buzz, 44_100, muffled)) < energy(&buzz) * 0.01);
        let room = Space {
            room: true,
            ..Space::default()
        };
        let wet = apply(&[1.0; 100], 44_100, room);
        assert!(wet.len() > 100 && energy(&wet[100..]) > 0.0);
        assert_eq!(apply(&buzz, 44_100, Space::default()), buzz);
    }

    #[test]
    fn panning_keeps_the_centre_at_full_volume() {
        let [l, r] = stereo(0.5, 0.0);
        assert!((l - 0.5).abs() < 1e-4 && (r - 0.5).abs() < 1e-4);
        let [l, r] = stereo(0.5, 0.8);
        assert!(r > l);
    }
}
