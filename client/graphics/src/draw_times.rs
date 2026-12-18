//! 一帧绘制里各阶段的 CPU 耗时。

use std::time::Duration;

/// 最近一帧 `draw` 里各阶段的耗时（毫秒），用来找帧时间里没被别处计到的部分。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawTimes {
    /// 向显示表面要下一张图（垂直同步或交换链满了会在这里等）。
    pub acquire: f32,
    /// 记录场景绘制命令。
    pub scene: f32,
    /// 界面：网格化、上传、记录。
    pub hud: f32,
    /// 提交给显卡队列。
    pub submit: f32,
    /// 呈现（有的呈现模式在这里等）。
    pub present: f32,
}

impl DrawTimes {
    pub(crate) fn of(d: [Duration; 5]) -> Self {
        let ms = |i: usize| d[i].as_secs_f32() * 1000.;
        Self {
            acquire: ms(0),
            scene: ms(1),
            hud: ms(2),
            submit: ms(3),
            present: ms(4),
        }
    }

    pub fn total(&self) -> f32 {
        self.acquire + self.scene + self.hud + self.submit + self.present
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_times_convert_to_milliseconds_and_add_up() {
        let t = DrawTimes::of([
            Duration::from_micros(500),
            Duration::from_millis(1),
            Duration::from_micros(250),
            Duration::from_micros(250),
            Duration::from_millis(2),
        ]);
        assert_eq!(
            (t.acquire, t.scene, t.hud, t.submit, t.present),
            (0.5, 1., 0.25, 0.25, 2.)
        );
        assert!((t.total() - 4.).abs() < 1e-6);
    }
}
