//! `/time` 与 `/weather` 命令执行：统一操作 [`VoxelGame`] 的权威环境状态。

use super::Overlay;
use mw_chat::TimeOp;
use mw_play::VoxelGame;

impl Overlay {
    /// 执行 `/time` 子命令；只调整视觉太阳偏移与冻结状态，绝不改动 `sim_ms`。
    pub(super) fn time(&mut self, op: TimeOp, game: &mut VoxelGame) {
        match op {
            TimeOp::Set(t) => {
                game.set_time_hours(t.0);
                self.clock.sync_from_environment(&game.environment_view());
                self.say_ok(format!("时间已设为 {}", self.clock.text()));
            }
            TimeOp::Add(h) => {
                game.add_time_hours(h);
                self.clock.sync_from_environment(&game.environment_view());
                self.say_ok(format!("现在是 {}", self.clock.text()));
            }
            TimeOp::Query => {
                let view = game.environment_view();
                self.clock.sync_from_environment(&view);
                let day = if view.is_night { "夜晚" } else { "白天" };
                let state = if game.time_frozen() {
                    "，时间已停止"
                } else {
                    ""
                };
                self.say_ok(format!("现在是 {}（{day}{state}）", self.clock.text()));
            }
            TimeOp::Freeze(on) => {
                game.set_time_frozen(on);
                self.clock.freeze(on);
                self.say_ok(if on {
                    "时间已停止"
                } else {
                    "时间继续流逝"
                });
            }
        }
    }

    /// 执行 `/weather` 命令，支持短名或完整 `namespace:path`。
    pub(super) fn weather(&mut self, id: &str, game: &mut VoxelGame) {
        match game.set_weather(id) {
            Ok(resolved) => self.say_ok(format!("天气已设为 {resolved}")),
            Err(e) => self.say_fail(e),
        }
    }
}
