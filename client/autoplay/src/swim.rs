//! 水：认出含水的格，气不够了先浮上来换气。

use crate::bot::Bot;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

/// 气剩这么多毫秒就去换气。
const LOW_AIR: u32 = 7_000;

impl Bot {
    /// 这一格是水，或长着水草之类泡在水里的东西。
    pub(crate) fn wet(&self, p: BlockPos) -> bool {
        let reg = self.game.registry();
        self.name(p).contains("water")
            || self
                .game
                .block(p)
                .is_some_and(|b| reg.submerged_in(b).is_some())
    }

    /// 眼睛在水里。
    pub(crate) fn under_water(&self) -> bool {
        let e = self.eye();
        self.wet(BlockPos::new(
            e.x.floor() as i32,
            e.y.floor() as i32,
            e.z.floor() as i32,
        ))
    }

    /// 气不够了就往上游，头顶有石头就挖开，直到能换气。
    pub(crate) fn breathe(&mut self) {
        let air = self.last.as_ref().map_or(u32::MAX, |o| o.vitals.air_ms);
        if self.surfacing || air > LOW_AIR || !self.under_water() {
            return;
        }
        self.surfacing = true;
        let deaths = self.diary.all.deaths;
        for i in 0..240 {
            if self.diary.all.deaths > deaths || !self.under_water() {
                break;
            }
            let lid = self.cell().offset([0, 2, 0]);
            if i % 20 == 19 && self.is_solid(lid) {
                let _ = self.break_cell(lid);
            }
            let mut input = FrameInput::default();
            input.movement.jump = true;
            self.tick(input);
        }
        // 露头后多喘几口，把气补回来。
        for _ in 0..60 {
            let mut input = FrameInput::default();
            input.movement.jump = true;
            self.tick(input);
        }
        self.surfacing = false;
    }
}
