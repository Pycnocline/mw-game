//! 插帧现在是什么状况：数了多少帧、隔多久送一张、没生成时是为什么。
use super::Generation;
use crate::Renderer;

/// 送出画面的计数，从装上生成器算起。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presented {
    /// 真实画出来的帧。
    pub real: u64,
    /// 生成的帧。
    pub generated: u64,
}

/// 什么时候生成，由使用方定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// 真实帧够快、够稳才生成。
    #[default]
    Auto,
    /// 先不生成，生成器留着，随时能接着来。
    Paused,
    /// 不看真实帧率，画面连续就生成。给检查和对比用，真实帧太慢时画面错得明显。
    Always,
}

/// 最近一帧的状况。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// 在生成。
    Running,
    /// 刚开始或刚断开，等几帧就好。
    #[default]
    Starting,
    /// 真实帧率太低。
    Slow,
    /// 一打开真实帧就掉下去，过一阵再试。
    Struggling,
    /// 这一帧没有运动信息：超分没开或没能启用。
    NoMotion,
    /// 使用方叫停了。
    Paused,
}

impl Renderer {
    /// 是否装着生成器。
    pub fn generating(&self) -> bool {
        self.generation.is_some()
    }

    /// 定下什么时候生成。没装生成器时不起作用，重新装上后回到 [`Mode::Auto`]。
    pub fn set_generation_mode(&mut self, mode: Mode) {
        if let Some(g) = &mut self.generation {
            g.pace.mode = mode;
        }
    }

    /// 最近一帧的状况；没装生成器时为 `None`。
    pub fn generation_state(&self) -> Option<State> {
        self.generation.as_ref().map(|g| g.state)
    }

    /// 生成器中途出错被撤掉的原因。
    pub fn frame_generation_problem(&self) -> Option<&str> {
        self.generation_problem.as_deref()
    }

    /// 送出过多少帧；没装生成器或离屏时为 `None`。
    pub fn presented(&self) -> Option<Presented> {
        Some(self.presenter()?.presented())
    }

    /// 真实帧画好到生成帧送出、生成帧送出到下一张真实帧画好，各隔多少毫秒（平滑过）。
    /// 两个数接近才是均匀的。还没送过生成帧时为 `None`。
    pub fn presented_gaps(&self) -> Option<[f32; 2]> {
        self.presenter()?.gaps()
    }

    fn presenter(&self) -> Option<&super::Presenter> {
        let Generation { presenter, .. } = self.generation.as_ref()?;
        presenter.as_ref()
    }
}
