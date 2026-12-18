//! 死亡的记录：聊天提示、死亡画面的死因，以及地图上保留最近三个死亡点。

use super::Overlay;
use mw_chat::Kind;
use mw_play::Death;

/// 地图上最多保留的死亡点个数。
const KEEP: usize = 3;
const PREFIX: &str = "死亡点";

impl Overlay {
    /// 玩家死了：写进聊天、显示死亡画面，并在地图上记一个死亡点。
    pub fn on_death(&mut self, d: &Death) {
        let cause = d.source.cause();
        self.death_cause = Some(match d.relic {
            Some(_) => format!("{cause}，物品留在了遗物箱里"),
            None => cause.to_string(),
        });
        let at = [
            d.at.x.floor() as i32,
            d.at.y.floor() as i32,
            d.at.z.floor() as i32,
        ];
        self.chat.say(
            Kind::System,
            format!("你{cause}（{} {} {}）", at[0], at[1], at[2]),
            self.now,
        );
        let mut marks: Vec<(u32, String)> = self
            .waypoints
            .list()
            .iter()
            .filter_map(|w| {
                let n = w.name.strip_prefix(PREFIX)?.trim().parse::<u32>().ok()?;
                Some((n, w.name.clone()))
            })
            .collect();
        marks.sort();
        let next = marks.last().map_or(1, |m| m.0 + 1);
        while marks.len() >= KEEP {
            let (_, old) = marks.remove(0);
            self.waypoints.remove(&old);
        }
        self.waypoints.add(&format!("{PREFIX} {next}"), at);
        self.save_waypoints();
    }

    /// 重生后收起死亡画面。
    pub fn on_respawn(&mut self) {
        self.death_cause = None;
    }
}
