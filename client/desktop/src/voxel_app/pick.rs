//! 中键选取：把准星对着的方块、机器或掉落物换到手上，规则见 `mw_play::Pick`。

use super::Play;
use mw_play::FrameOutput;
use std::time::{Duration, Instant};

impl Play {
    /// 本帧按过中键就选取；生存模式背包里没有时在屏幕上提示。
    pub(super) fn do_pick(&mut self, out: &FrameOutput) {
        if !std::mem::take(&mut self.pick) {
            return;
        }
        let eye = out.camera.eye.to_array();
        let dir = self.game.player().look.direction().to_array();
        let game = &mut self.game;
        let note = self
            .vui
            .ui
            .with_survival(|s| game.pick_look(s, out.target, eye, dir));
        if let Some(text) = note {
            self.notice = (text, Instant::now() + Duration::from_secs(2));
        }
    }
}
