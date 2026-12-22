//! 混音输出协议：旧分类兼容映射、播放指令与后端接口。

use crate::{Channel, Sound, Space};

/// 旧的四分类混音枚举，过渡期映射到六通道 [`Channel`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Movement,
    Blocks,
    Player,
    Ui,
    /// 环境声：雨、雷。
    Ambient,
}

impl Category {
    /// 映射到六通道 [`Channel`]。
    pub const fn channel(self) -> Channel {
        match self {
            Self::Movement => Channel::Movement,
            Self::Blocks => Channel::Blocks,
            Self::Player => Channel::Creatures,
            Self::Ui => Channel::Ui,
            Self::Ambient => Channel::Ambient,
        }
    }
}

/// 要后端真正播放的一条指令。`file` 为空表示资源包里没有，后端用 [`crate::synth`] 的占位音。
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    /// 内置枚举音效（由 [`crate::Cue`] 提交时为 `Some`）；开放登记音效为 `None`。
    pub sound: Option<Sound>,
    /// 规范化命名空间 ID，如 `base:step.stone` 或 `pack:machine.hum`。
    pub id: String,
    /// 兼容旧资源表的短键名，如 `step.stone`；开放音效为去除 `base:` 前缀后的键或原 ID。
    pub key: String,
    /// 所属六通道混音分类。
    pub channel: Channel,
    /// 解析出的资源包文件名。
    pub file: Option<String>,
    /// 可选世界空间位置。
    pub at: Option<[f32; 3]>,
    /// 已乘过总音量、通道音量、失焦静音与距离衰减，范围 `0.0..=1.0`。
    pub volume: f32,
    /// 播放音高倍率，范围 `0.25..=4.0`。
    pub pitch: f32,
    /// 方位、水下与室内效果。
    pub space: Space,
}

/// 出声的一层。真正的声卡后端实现它；测试用 [`Recorder`]。
pub trait Backend {
    /// 播放一条混音通过的指令。
    fn play(&mut self, play: &Play);

    /// 取出一次性的后端状态提示（如设备断开回退到无声模式）。
    fn take_notice(&mut self) -> Option<String> {
        None
    }
}

/// 把收到的指令记下来，不出声。没有声卡时也用它。
#[derive(Debug, Default)]
pub struct Recorder {
    pub played: Vec<Play>,
}

impl Backend for Recorder {
    fn play(&mut self, play: &Play) {
        self.played.push(play.clone());
    }
}
