//! 在线玩家的体征与饮食按游戏时间推进：自然回血、饥饿、熔岩、溺水与虚空。
//!
//! 只依赖游戏时间，与更新频率、步长无关：游戏时间被切成固定的 [`QUANTUM_MS`] 格，宿主每刻只数
//! 跨过了几格，每一格作为一次独立的 `run_life(Tick)` 提交（体征与饮食同一次），所以无论每刻走
//! 25 ms 还是 250 ms，同一游戏时刻上的状态完全相同；不满一格的零头留给下一刻，不会丢也不会重复。
//! 一格之内周围情况视为不变（取格末的位置，与单机“每帧一段”的做法同义）。
//!
//! “在线”指当前有位姿租约或最近活跃过的玩家：玩家一入线就以当时的格为基线，不补离线或
//! 未入线期间的时间（服务端关着时世界时间也不走）；玩家离线后基线作废。死亡后时间不再流逝。
//! 一刻最多补 [`MAX_CATCH_UP`] 格，超出的不补（只有宿主长时间卡住才会发生）。
//! 每一格都走 [`AuthorityState::plan_tick`] 与 `commit_hurt`：先落交接日志再提交，推进里死亡时遗物也同批办完。
//! 敌怪对玩家的命中在同一处取走：每名玩家的命中按 `at_ms` 排序，夹在格与格之间依次受伤，见 `mob_hits`。

use super::handoff::Ledger;
use super::state::AuthorityState;
use anyhow::Result;
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeSet;

/// 推进的格长，游戏毫秒。小于体征域的单次上限，且是它 50 ms 步长的整数倍，所以不留残余。
pub(super) const QUANTUM_MS: u64 = 1_000;
/// 命令与查询之后视为在线的时长（墙钟毫秒，只用来判断谁在线，不参与推进量）。
const ONLINE_TTL_MS: u64 = 15_000;
/// 一刻最多补的格数。
pub(super) const MAX_CATCH_UP: u64 = 120;

impl AuthorityState {
    /// 在线且已入场的玩家：有位姿租约，或最近有命令与查询。
    pub(super) fn online_players(&self) -> BTreeSet<u64> {
        let wall = self.started.elapsed().as_millis() as u64;
        let active = self
            .active_players
            .iter()
            .filter(|(_, &at)| wall.saturating_sub(at) <= ONLINE_TTL_MS)
            .map(|(&p, _)| p);
        let seen = self.presence.ids().chain(active);
        seen.filter(|p| self.vitals.rec(p.0).is_some() && self.diets.get(p.0).is_some())
            .map(|p| p.0)
            .collect()
    }

    /// 宿主每刻调一次。
    pub(super) fn tick_life(&mut self) -> Result<()> {
        self.wake_at_day();
        self.tick_fishing();
        let now = self.world.now_ms();
        let slot = now / QUANTUM_MS;
        let online = self.online_players();
        let mut hits = self.collect_mob_hits(&online);
        self.diets.clock.retain(|p, _| online.contains(p));
        for player in online {
            let mut queue = hits.remove(&player).unwrap_or_default();
            let Some(&seen) = self.diets.clock.get(&player) else {
                self.diets.clock.insert(player, slot);
                self.apply_mob_hits(player, &mut queue, None);
                continue;
            };
            self.diets.clock.insert(player, slot);
            for done in seen + 1..=seen + slot.saturating_sub(seen).min(MAX_CATCH_UP) {
                // 第 `done` 格结束于 `done * QUANTUM_MS`：此前发生的命中先扣，再推进这一格。
                self.apply_mob_hits(player, &mut queue, Some(done * QUANTUM_MS));
                if let Err(e) = self.advance_life(PlayerId(player), now) {
                    // 单个玩家这一格推不动（例如死亡处的区块未加载）不拖垮整个模拟刻。
                    eprintln!("mw-network: life tick for player {player} skipped: {e:#}");
                    break;
                }
            }
            self.apply_mob_hits(player, &mut queue, None);
        }
        Ok(())
    }

    /// 推进一名玩家一格。死亡中的玩家时间不流逝，直接略过。
    fn advance_life(&mut self, player: PlayerId, now: u64) -> Result<()> {
        if self.vitals.rec(player.0).is_none_or(|r| r.is_dead()) {
            return Ok(());
        }
        let env = self.surroundings(player);
        let act = self.diets.take_activity(player.0);
        let plan = self.plan_tick(player, QUANTUM_MS as u32, env, act)?;
        self.commit_hurt(plan, (player, OpId(0), now, Digest(0)), Ledger::Server, &[])?;
        Ok(())
    }
}
