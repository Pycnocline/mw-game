//! 插帧此刻有没有生效。客户端每帧填，界面只负责写成一句话。

/// 插帧此刻的状况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameGenLive {
    /// 在插：每秒真实画出的帧和一共送出的帧。
    Sending {
        /// 真实帧。
        real: u16,
        /// 真实帧加生成帧。
        sent: u16,
    },
    /// 刚开始或刚断开，马上就好。
    Starting,
    /// 真实帧不到 50。
    Slow,
    /// 玩家把帧率上限设得太低。
    Capped,
    /// 一插真实帧就掉下去，过一阵再试。
    Struggling,
    /// 超分没有启用，没有运动信息。
    NoMotion,
    /// 屏幕每秒刷新的次数太少，多送的画面显示不出来。
    Screen(u16),
    /// 真实帧已经接近屏幕的刷新率，不需要插。
    CaughtUp(u16),
}

impl FrameGenLive {
    /// 左上角和 F3 显示的完整说法。
    pub fn text(self) -> String {
        self.say("ui.framegen.")
    }

    /// 设置里那一行放得下的短说法。
    pub fn brief(self) -> String {
        match self {
            Self::Sending { .. } => self.text(),
            _ => self.say("ui.framegen.brief."),
        }
    }

    fn say(self, group: &str) -> String {
        let (key, args) = match self {
            Self::Sending { real, sent } => ("sending", vec![("real", real), ("sent", sent)]),
            Self::Starting => ("starting", vec![]),
            Self::Slow => ("slow", vec![]),
            Self::Capped => ("capped", vec![]),
            Self::Struggling => ("struggling", vec![]),
            Self::NoMotion => ("no_motion", vec![]),
            Self::Screen(hz) => ("screen", vec![("hz", hz)]),
            Self::CaughtUp(hz) => ("caught_up", vec![("hz", hz)]),
        };
        let args: Vec<_> = args.iter().map(|(k, n)| (*k, n.to_string())).collect();
        let args: Vec<_> = args.iter().map(|(k, n)| (*k, n.as_str())).collect();
        crate::i18n::tr_args(&format!("{group}{key}"), &args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_words_and_the_short_ones_fit_the_row() {
        let all = [
            FrameGenLive::Sending {
                real: 120,
                sent: 240,
            },
            FrameGenLive::Starting,
            FrameGenLive::Slow,
            FrameGenLive::Capped,
            FrameGenLive::Struggling,
            FrameGenLive::NoMotion,
            FrameGenLive::Screen(60),
            FrameGenLive::CaughtUp(144),
        ];
        for live in all {
            assert!(!live.text().contains("ui.framegen"), "{live:?} 没有文字");
            let brief = live.brief();
            assert!(!brief.contains("ui.framegen"), "{live:?} 没有短文字");
            assert!(brief.chars().count() <= 19, "{brief} 会压到左边的名字");
        }
    }
}
