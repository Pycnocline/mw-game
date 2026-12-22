//! 多人睡觉：逐个记下已经躺下的玩家，同维度在线的人都躺下才跳夜。
//!
//! 客户端没有“睡眠中”状态，服务端按结果判定：用过床之后仍在原地、床还在、没有掉血，
//! 就算还在睡；走开、床被拆、受伤或离线即醒。记录只在内存里，重启后重新躺下即可。

use super::state::AuthorityState;
use mw_session::PlayerId;

/// 离开躺下位置超过这么远（米）算起身。
const WAKE_DISTANCE: f32 = 1.5;

/// 一名已躺下玩家的快照。
#[derive(Clone, Copy)]
pub(super) struct Sleeper {
    bed: [i32; 3],
    feet: Option<[f32; 3]>,
    health: u32,
}

impl AuthorityState {
    fn health_of(&self, player: PlayerId) -> u32 {
        self.vitals.rec(player.0).map_or(0, |r| r.health())
    }

    fn still_asleep(&self, player: PlayerId) -> bool {
        let Some(s) = self.sleepers.get(&player) else {
            return false;
        };
        let moved = match (s.feet, self.player_position(player)) {
            (Some(a), Some(b)) => {
                (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>() > WAKE_DISTANCE.powi(2)
            }
            _ => false,
        };
        !moved && self.health_of(player) >= s.health && super::exec_respawn::bed_stands(self, s.bed)
    }

    /// `player` 现在躺下后，是否同维度在线的人全都睡着了。其他维度的玩家不参与。
    pub(super) fn all_asleep_with(&self, player: PlayerId) -> bool {
        let dim = self.dims.current(player).dim;
        self.online_players()
            .into_iter()
            .map(PlayerId)
            .filter(|&p| p != player && self.dims.current(p).dim == dim)
            .all(|p| self.still_asleep(p))
    }

    /// 睡觉命令通过后记下这名玩家；白天用床只绑定重生点，不算躺下。跳夜后全体起身。
    pub(super) fn note_sleep(&mut self, player: PlayerId, bed: [i32; 3], skipped: bool) {
        if skipped {
            self.sleepers.clear();
        } else if self.wildlife.is_night() {
            let sleeper = Sleeper {
                bed,
                feet: self.player_position(player),
                health: self.health_of(player),
            };
            self.sleepers.insert(player, sleeper);
        }
    }

    /// 天亮后旧的躺下记录作废。
    pub(super) fn wake_at_day(&mut self) {
        if !self.sleepers.is_empty() && !self.wildlife.is_night() {
            self.sleepers.clear();
        }
    }
}
