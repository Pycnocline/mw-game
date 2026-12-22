//! 蜂鸣器音效：附近有鸣响中的蜂鸣器时隔一会儿响一声，音量随距离减小，停响后不再补播。
//!
//! 单机与联机都只看方块外观（`base:alarm_horn_lit`），不需要协议。只跟最近的一个。

use mw_audio::{attenuation, Cue, Sound};

/// 听得见的最远距离（格）。
pub const RADIUS: f32 = 24.0;
/// 两声之间的间隔（秒）。
const REPEAT_S: f32 = 1.2;
/// 没有蜂鸣器时隔多久再找一次（秒）。
const POLL_S: f32 = 0.25;

/// 蜂鸣器音效的跨帧状态。
#[derive(Default)]
pub struct HornSound {
    wait: f32,
}

impl HornSound {
    /// 推进一帧。到点才调用 `nearest` 找最近的鸣响蜂鸣器；返回这一帧该播的声音。
    pub fn update(
        &mut self,
        dt: f32,
        listener: [f32; 3],
        nearest: impl FnOnce() -> Option<[f32; 3]>,
    ) -> Option<Cue> {
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        let Some(at) = nearest() else {
            self.wait = POLL_S;
            return None;
        };
        self.wait = REPEAT_S;
        let volume = attenuation(Some(at), Some(listener), Some(RADIUS));
        (volume > 0.0).then(|| Cue::new(Sound::Horn).at(at).volume(volume))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: [f32; 3] = [0.0; 3];

    /// 以 0.1 秒一帧走 `frames` 帧，返回播放的帧号。
    fn run(horn: &mut HornSound, frames: u32, at: Option<[f32; 3]>) -> Vec<u32> {
        (0..frames)
            .filter(|_| horn.update(0.1, EAR, || at).is_some())
            .collect()
    }

    #[test]
    fn repeats_while_sounding_and_stops_after() {
        let mut horn = HornSound::default();
        // 首帧就响，之后每 1.2 秒一声：60 帧是 6 秒，应响 5 声。
        let played = run(&mut horn, 60, Some([3.0, 0.0, 0.0]));
        assert_eq!(played.len(), 5, "{played:?}");
        assert_eq!(played[0], 0);
        assert!(run(&mut horn, 60, None).is_empty());
        // 再次鸣响，最多等一个查找间隔。
        assert!(run(&mut horn, 4, Some([3.0, 0.0, 0.0])).len() == 1);
    }

    #[test]
    fn volume_falls_with_distance_and_far_horns_are_silent() {
        let volume = |x: f32| {
            HornSound::default()
                .update(0.1, EAR, || Some([x, 0.0, 0.0]))
                .map(|c| c.volume)
        };
        assert!(volume(2.0).unwrap() > volume(20.0).unwrap());
        assert_eq!(volume(RADIUS), None);
    }
}
