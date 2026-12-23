//! 爆炸声：远的晚到、发闷；同时到的合成一声，越大越响越低。

use mw_audio::{Cue, Sound};
use mw_play::Boom;

/// 听得见的最远距离（格），与混音器里爆炸的听距一致。
const REACH: f32 = 256.0;
/// 超过这个距离只听得到闷响。
const FAR: f32 = 48.0;
/// 声音每秒走多少格。比真实慢一些，才听得出先看见后听见。
const SPEED: f32 = 170.0;
/// 到达时间和位置都很近的几处并成一声。
const MERGE_SECS: f32 = 0.15;
const MERGE_BLOCKS: f32 = 24.0;
/// 同时在路上的最多几声。
const MAX_PENDING: usize = 16;

/// 还在路上的一声：剩余秒数与爆炸。
#[derive(Default)]
pub struct BlastSound {
    /// 已经读到的爆炸序号。
    pub seen: u64,
    pending: Vec<(f32, Boom)>,
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

impl BlastSound {
    /// 收下新的爆炸，推进 `dt` 秒，返回这一帧传到耳边的声音。
    pub fn update(&mut self, dt: f32, ear: [f32; 3], seen: u64, new: &[Boom]) -> Vec<Cue> {
        self.seen = seen;
        for boom in new {
            let far = distance(boom.at, ear);
            if far >= REACH {
                continue;
            }
            let delay = far / SPEED;
            let near = self.pending.iter_mut().find(|(wait, other)| {
                (*wait - delay).abs() < MERGE_SECS && distance(other.at, boom.at) < MERGE_BLOCKS
            });
            if let Some((_, other)) = near {
                other.charges = other.charges.saturating_add(boom.charges);
            } else if self.pending.len() < MAX_PENDING {
                self.pending.push((delay, *boom));
            }
        }
        let mut cues = Vec::new();
        self.pending.retain_mut(|(wait, boom)| {
            *wait -= dt;
            if *wait > 0.0 {
                return true;
            }
            cues.push(cue(ear, *boom));
            false
        });
        cues
    }
}

fn cue(ear: [f32; 3], boom: Boom) -> Cue {
    // 0（一个）到 1（两百五十六个以上）。
    let size = ((boom.charges.max(1) as f32).log2() / 8.0).min(1.0);
    let sound = if distance(boom.at, ear) > FAR {
        Sound::BlastFar
    } else {
        Sound::Blast
    };
    Cue::new(sound)
        .at(boom.at)
        .volume(0.65 + 0.35 * size)
        .pitch(1.1 - 0.25 * size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: [f32; 3] = [0.0; 3];

    fn boom(x: f32, charges: u32) -> Boom {
        Boom {
            at: [x, 0.0, 0.0],
            charges,
            ..Boom::default()
        }
    }

    #[test]
    fn a_far_blast_arrives_late_and_muffled() {
        let mut b = BlastSound::default();
        assert!(b.update(0.1, EAR, 1, &[boom(170.0, 1)]).is_empty());
        assert!(b.update(0.8, EAR, 1, &[]).is_empty());
        let cues = b.update(0.2, EAR, 1, &[]);
        assert_eq!(cues[0].sound, Sound::BlastFar);
        assert!(b.update(0.1, EAR, 2, &[boom(400.0, 9)]).is_empty() && b.pending.is_empty());
    }

    #[test]
    fn a_heap_going_off_together_is_one_bigger_sound() {
        let mut b = BlastSound::default();
        let small = b.update(0.1, EAR, 1, &[boom(4.0, 1)]);
        let many: Vec<Boom> = (0..50).map(|_| boom(5.0, 1_000)).collect();
        let big = b.update(0.1, EAR, 51, &many);
        assert_eq!((small.len(), big.len()), (1, 1));
        assert_eq!(big[0].sound, Sound::Blast);
        assert!(big[0].volume > small[0].volume && big[0].pitch < small[0].pitch);
    }
}
