//! `/time` 与 `/weather` 命令执行：统一操作 [`VoxelGame`] 的权威环境状态。

use super::Overlay;
use mw_chat::TimeOp;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 执行 `/time` 子命令；只调整视觉太阳偏移与冻结状态，绝不改动 `sim_ms`。
    pub(super) fn time(&mut self, op: TimeOp, game: &mut VoxelGame) {
        match op {
            TimeOp::Set(t) => {
                game.set_time_hours(t.0);
                self.clock.sync_from_environment(&game.environment_view());
                self.say_ok(tr_args(
                    "desk.exec.time_set",
                    &[("time", &self.clock.text())],
                ));
            }
            TimeOp::Add(h) => {
                game.add_time_hours(h);
                self.clock.sync_from_environment(&game.environment_view());
                self.say_ok(tr_args(
                    "desk.exec.time_now",
                    &[("time", &self.clock.text())],
                ));
            }
            TimeOp::Query => {
                let view = game.environment_view();
                self.clock.sync_from_environment(&view);
                let day = tr(if view.is_night {
                    "desk.exec.night"
                } else {
                    "desk.exec.day"
                });
                let state = if game.time_frozen() {
                    tr("desk.exec.time_frozen_tail")
                } else {
                    String::new()
                };
                self.say_ok(tr_args(
                    "desk.exec.time_query",
                    &[
                        ("time", &self.clock.text()),
                        ("day", &day),
                        ("state", &state),
                    ],
                ));
            }
            TimeOp::Freeze(on) => {
                game.set_time_frozen(on);
                self.clock.freeze(on);
                self.say_ok(tr(if on {
                    "desk.exec.time_stopped"
                } else {
                    "desk.exec.time_resumed"
                }));
            }
        }
    }

    /// 执行 `/weather` 命令，支持短名或完整 `namespace:path`。
    pub(super) fn weather(&mut self, id: &str, game: &mut VoxelGame) {
        match game.set_weather(id) {
            Ok(resolved) => {
                self.say_ok(tr_args("desk.exec.weather_set", &[("weather", &resolved)]))
            }
            Err(e) => self.say_fail(e),
        }
    }
}
