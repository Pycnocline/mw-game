//! 宿主无关的经济接线：单机与服务端各自只做世界读写，规则与账本都在这里。
//!
//! 精英怪倒下发奖励袋：按词缀数与离基地距离定档（[`elite_bag_tier`]），经经济系统签发并开袋，
//! 再从收件仓提走本次开出的物品，回执交给宿主放进背包或掉落。
//! 签发键取“精英基数 + 生物编号”，同一只怪重复结算只发一次。
//! 全部为整数运算，只依赖调用方给出的游戏时刻。

use crate::EconomySystem;
use mw_runtime::System;
use std::collections::BTreeMap;

/// 存档域名：单机与服务端同名同字节。
pub const ECONOMY_STATE_DOMAIN: &str = "economy_state";
/// 精英奖励袋的签发键基数，低于内部保留段，与任务签发键（取最大值附近）分开。
pub const ELITE_EVENT_BASE: u64 = 1 << 62;
/// 每远一段距离（格）精英袋升一档，待平衡。
pub const TIER_STEP_BLOCKS: u32 = 1024;
/// 奖励袋最高档。
pub const MAX_TIER: u8 = 4;

/// 精英奖励袋的档位：词缀数（至少按一个算）加距离段数，封顶四档，待平衡。
pub fn elite_bag_tier(affixes: u32, dist_blocks: u32) -> u8 {
    let tier = affixes
        .max(1)
        .saturating_add(dist_blocks / TIER_STEP_BLOCKS)
        .min(u32::from(MAX_TIER));
    tier as u8
}

/// 水平距离（格，向下取整）：毫米坐标的 x、z 到原点。
pub fn horizontal_blocks(pos_mm: [i64; 3]) -> u32 {
    let (x, z) = (i128::from(pos_mm[0] / 1_000), i128::from(pos_mm[2] / 1_000));
    let sq = (x * x + z * z) as u128;
    u32::try_from(sq.isqrt()).unwrap_or(u32::MAX)
}

/// 经济宿主：持有账本，单机与服务端各一份。
#[derive(Clone)]
pub struct EconomyHost {
    sys: EconomySystem,
}

impl EconomyHost {
    /// 空账本；种子决定奖励袋抽签序列。
    pub fn new(seed: u64) -> Self {
        Self {
            sys: EconomySystem::seeded(seed),
        }
    }

    /// 读档：没有存档字节则空账本。壳层为四字节版本号加账本字节。
    pub fn open(seed: u64, bytes: Option<&[u8]>) -> Result<Self, String> {
        let Some(bytes) = bytes else {
            return Ok(Self::new(seed));
        };
        let (head, body) = bytes.split_at_checked(4).ok_or("经济存档被截断")?;
        let version = u32::from_le_bytes(head.try_into().map_err(|_| "经济存档被截断")?);
        Ok(Self {
            sys: EconomySystem::seeded(seed).restore(version, body)?,
        })
    }

    /// 存档字节：版本号加账本字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = self.sys.version().to_le_bytes().to_vec();
        out.extend(self.sys.save());
        out
    }

    fn cmd(&mut self, now_ms: u64, text: &str) -> Result<Vec<u8>, String> {
        let now = now_ms.max(self.sys.now_ms);
        self.sys.command_as(0, now, text.as_bytes())
    }

    fn inbox(&self, player: u64) -> BTreeMap<String, u32> {
        self.sys
            .pockets
            .get(&player)
            .map(|p| p.inbox.clone())
            .unwrap_or_default()
    }

    /// 精英怪倒下：发一只对应档位的奖励袋并开袋，返回本次开出的物品（键，数量）。
    /// 同一只怪重复结算返回空；账本命令失败时账本不变。
    pub fn elite_kill(
        &mut self,
        now_ms: u64,
        (actor_id, player): (u64, u64),
        (affixes, dist_blocks): (u32, u32),
    ) -> Result<Vec<(String, u32)>, String> {
        if player == 0 {
            return Err("玩家编号 0 留给宿主".into());
        }
        if actor_id >= ELITE_EVENT_BASE {
            return Err("生物编号超出精英签发范围".into());
        }
        let tier = elite_bag_tier(affixes, dist_blocks);
        let event = ELITE_EVENT_BASE + actor_id;
        let mut next = self.clone();
        let before = next.inbox(player);
        let out = next.cmd(now_ms, &format!("bag_issue {event} {player} {tier}"))?;
        let seq = u64::from_le_bytes(out.try_into().map_err(|_| "签发回执无效")?);
        if next.sys.total_bags_issued == self.sys.total_bags_issued {
            return Ok(Vec::new());
        }
        next.cmd(now_ms, &format!("bag_open {player} {tier} {seq} 1"))?;
        let mut got = Vec::new();
        for (key, have) in next.inbox(player) {
            let n = have - before.get(&key).copied().unwrap_or(0);
            if n > 0 {
                next.sys.command_as(
                    player,
                    now_ms.max(next.sys.now_ms),
                    format!("take {key} {n}").as_bytes(),
                )?;
                got.push((key, n));
            }
        }
        *self = next;
        Ok(got)
    }
}

#[cfg(test)]
mod tests;
