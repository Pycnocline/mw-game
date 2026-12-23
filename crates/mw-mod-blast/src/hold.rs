//! 等区块载入：波经过的区块不在内存里时，炸掉的格子写不进去，所以整个爆炸域停下来等，
//! 引信跟着顺延，区块回来后从停下的地方接着炸。
//!
//! 读档后的头一次推进一定先停一次，让宿主把在场的实体登记下来；读档时世界还在逐块载入，
//! 所以连波将要进入的相邻区块也一起等。等满 [`HOLD_STEPS`] 仍没载入（玩家走远了）就不再等，
//! 照常炸完，没加载的地方保持原样。

use crate::cell::BlastRead;
use crate::wave::Wave;
use crate::{BlastState, Pos, STEP_MS};
use mw_runtime::shift;

/// 至多等这么多步，合游戏时间 5 秒。
const HOLD_STEPS: u64 = 5000 / STEP_MS;

/// 等待的进度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Hold {
    /// 刚读档，相邻区块也要等。
    resuming: bool,
    /// 已经等了多少步，区块齐了归零。
    waited: u64,
}

impl Hold {
    /// 读回了一片没传完的波。
    pub(crate) fn resume(&mut self) {
        *self = Self {
            resuming: true,
            waited: 0,
        };
    }
}

impl BlastState {
    /// 这次推进要不要停下来等。要等时时钟照走，引信顺延，波不动。
    pub(crate) fn waiting(&mut self, view: &dyn BlastRead) -> bool {
        let gap = (self.now_ms / STEP_MS).saturating_sub(self.steps);
        let Some(wave) = self.wave.as_ref().filter(|w| gap > 0 && !w.settled()) else {
            return false;
        };
        let Hold { resuming, waited } = self.hold;
        let first = resuming && waited == 0;
        if !first && wave.is_loaded(view, resuming) {
            self.hold = Hold::default();
            return false;
        }
        if waited >= HOLD_STEPS {
            self.hold.resuming = false;
            return false;
        }
        self.hold.waited += gap;
        self.delay(gap);
        true
    }
}

impl Wave {
    /// 铺开的区块是否都在内存里；`around` 为真时还看它们四周没查过的区块。
    fn is_loaded(&self, view: &dyn BlastRead, around: bool) -> bool {
        let loaded = |c: Pos| view.cell(c.map(|v| v * 16)).is_some();
        self.pages.iter().all(|page| {
            let near = |i: i32| {
                let d = [i % 3 - 1, i / 9 - 1, i / 3 % 3 - 1];
                let c = shift(page.chunk, d);
                self.index.contains_key(&c) || loaded(c)
            };
            loaded(page.chunk) && (!around || (0..27).all(near))
        })
    }
}
