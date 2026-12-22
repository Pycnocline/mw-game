//! 游戏里自动落下的地图标记：死亡点（个数与命名在路标域）与遗迹档案给出的矿床。

use super::Overlay;
use mw_chat::Kind;
use mw_play::Death;
use mw_ui::i18n::tr_args;

impl Overlay {
    /// 玩家死了：写进聊天、显示死亡画面，并在地图上记一个死亡点。
    pub fn on_death(&mut self, d: &Death) {
        let cause = d.source.cause();
        self.death_cause = Some(match d.relic {
            Some(_) => tr_args("desk.death.relic", &[("cause", cause)]),
            None => cause.to_string(),
        });
        let at = [
            d.at.x.floor() as i32,
            d.at.y.floor() as i32,
            d.at.z.floor() as i32,
        ];
        self.chat.say(
            Kind::System,
            tr_args(
                "desk.death.msg",
                &[
                    ("cause", cause),
                    ("x", &at[0].to_string()),
                    ("y", &at[1].to_string()),
                    ("z", &at[2].to_string()),
                ],
            ),
            self.now,
        );
        if let Err(e) = self.waypoints.record_death(at) {
            self.say_fail(tr_args("desk.overlay.waypoints_failed", &[("err", &e)]));
        }
    }

    /// 把档案柜给出的矿床记到地图上；同名标记已经有了就不重复记。
    pub fn on_archive_mark(&mut self, name: &str, at: [i32; 3]) {
        if self.waypoints.find(name).is_some() {
            return;
        }
        if let Err(e) = self.waypoints.add(name, at) {
            self.say_fail(tr_args("desk.overlay.waypoints_failed", &[("err", &e)]));
        }
    }

    /// 重生后收起死亡画面。
    pub fn on_respawn(&mut self) {
        self.death_cause = None;
    }
}
