//! 汽轮机音效：附近有叶轮在转的整机汽轮机组时一段接一段地嗡鸣，转得快音就高、声就大，停转就没了。
//!
//! 转速是画面里叶轮的转速，单机和联机一样。只跟最近的一台。

use mw_audio::synth::TURBINE_STEP_S;
use mw_audio::{attenuation, Cue, Sound};

/// 听得见的最远距离（格）。
pub const RADIUS: f32 = 48.0;
/// 没有在转的机组时隔多久再找一次（秒）。
const POLL_S: f32 = 0.25;
/// 刚开始转和满转速时的音高。
const PITCH: [f32; 2] = [0.55, 1.0];

/// 汽轮机音效的跨帧状态。
#[derive(Default)]
pub struct TurbineSound {
    wait: f32,
}

impl TurbineSound {
    /// 推进一帧。到点才调用 `nearest` 找最近的机组，答机身上离得最近的一点和转速 0..=1。
    pub fn update(
        &mut self,
        dt: f32,
        listener: [f32; 3],
        nearest: impl FnOnce() -> Option<([f32; 3], f32)>,
    ) -> Option<Cue> {
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        let Some((at, speed)) = nearest() else {
            self.wait = POLL_S;
            return None;
        };
        let pitch = PITCH[0] + (PITCH[1] - PITCH[0]) * speed;
        // 播得慢，一段就长，下一段也相应晚接。欠下的一点时间记着，免得越接越晚。
        self.wait = (self.wait + TURBINE_STEP_S / pitch).max(0.0);
        let near = attenuation(Some(at), Some(listener), Some(RADIUS));
        let volume = near * near * (0.3 + 0.7 * speed);
        (volume > 0.0).then(|| Cue::new(Sound::Turbine).at(at).volume(volume).pitch(pitch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: [f32; 3] = [0.0; 3];

    /// 以 0.1 秒一帧走 `frames` 帧，返回播放的帧号。
    fn run(sound: &mut TurbineSound, frames: u32, speed: Option<f32>) -> Vec<u32> {
        let near = speed.map(|s| ([4.0, 0.0, 0.0], s));
        (0..frames)
            .filter(|_| sound.update(0.1, EAR, || near).is_some())
            .collect()
    }

    #[test]
    fn clips_follow_on_while_it_turns_and_stop_after() {
        let mut sound = TurbineSound::default();
        // 满转速每 2 秒接一段，头一帧就响：9 秒里是第 0、2、4、6、8 秒这 5 段。
        assert_eq!(run(&mut sound, 90, Some(1.0)).len(), 5);
        assert!(run(&mut sound, 100, None).is_empty());
    }

    #[test]
    fn faster_is_higher_and_louder_and_far_sets_are_silent() {
        let cue = |x: f32, speed: f32| {
            TurbineSound::default().update(0.1, EAR, || Some(([x, 0.0, 0.0], speed)))
        };
        let (slow, fast) = (cue(4.0, 0.2).unwrap(), cue(4.0, 1.0).unwrap());
        assert!(slow.pitch < fast.pitch && slow.volume < fast.volume);
        assert!(cue(30.0, 1.0).unwrap().volume < fast.volume);
        assert_eq!(cue(RADIUS, 1.0), None);
    }
}
