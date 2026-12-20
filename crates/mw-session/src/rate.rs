//! 按已验 [`PlayerId`] 的命令与聊天限流（与连接和传输方式无关，跨 QUIC/TCP 共享额度）。

use crate::PlayerId;
use std::collections::{BTreeMap, VecDeque};

/// 单个玩家的聊天与命令频率限制配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateConfig {
    /// 单个时间窗口内允许发送的最大聊天条数。
    pub chat_max: u32,
    /// 聊天限流滑动窗口长度（毫秒）。
    pub chat_window_ms: u64,
    /// 单个时间窗口内允许提交的最大命令条数。
    pub cmd_max: u32,
    /// 命令限流滑动窗口长度（毫秒）。
    pub cmd_window_ms: u64,
}

impl Default for RateConfig {
    fn default() -> Self {
        Self {
            chat_max: 20,
            chat_window_ms: 5_000,
            cmd_max: 30,
            cmd_window_ms: 5_000,
        }
    }
}

/// 限流桶类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateKind {
    /// 聊天发送频率。
    Chat,
    /// 命令提交频率。
    Command,
}

#[derive(Default)]
struct PlayerBuckets {
    chat: VecDeque<u64>,
    cmd: VecDeque<u64>,
}

/// 按 [`PlayerId`] 计数的滑动窗口限流器。
///
/// 使用单调毫秒时间戳，时钟倒退时不会崩溃或误放行超额请求。
pub struct PlayerRateLimiter {
    cfg: RateConfig,
    players: BTreeMap<PlayerId, PlayerBuckets>,
}

impl PlayerRateLimiter {
    /// 按给定配置创建空限流器。
    pub fn new(cfg: RateConfig) -> Self {
        Self {
            cfg,
            players: BTreeMap::new(),
        }
    }

    /// 返回当前生效的限流配置。
    pub fn config(&self) -> RateConfig {
        self.cfg
    }

    /// 检查并扣减该玩家在指定类别下的一次额度；超限时返回 `Err(retry_after_ms)`。
    pub fn check(&mut self, player: PlayerId, kind: RateKind, now_ms: u64) -> Result<(), u64> {
        let (max, window_ms) = match kind {
            RateKind::Chat => (self.cfg.chat_max, self.cfg.chat_window_ms),
            RateKind::Command => (self.cfg.cmd_max, self.cfg.cmd_window_ms),
        };
        if max == 0 {
            return Err(window_ms.max(1));
        }
        let buckets = self.players.entry(player).or_default();
        let queue = match kind {
            RateKind::Chat => &mut buckets.chat,
            RateKind::Command => &mut buckets.cmd,
        };
        while let Some(&front) = queue.front() {
            if now_ms.saturating_sub(front) >= window_ms {
                queue.pop_front();
            } else {
                break;
            }
        }
        if queue.len() >= max as usize {
            let oldest = queue.front().copied().unwrap_or(now_ms);
            let elapsed = now_ms.saturating_sub(oldest);
            return Err(window_ms.saturating_sub(elapsed).max(1));
        }
        queue.push_back(now_ms);
        Ok(())
    }

    /// 清理指定玩家的限流记录（例如移除离线玩家时调用）。
    pub fn forget(&mut self, player: PlayerId) {
        self.players.remove(&player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_is_isolated_per_player_and_refills_after_window() {
        let mut rl = PlayerRateLimiter::new(RateConfig {
            chat_max: 2,
            chat_window_ms: 1_000,
            cmd_max: 1,
            cmd_window_ms: 500,
        });
        let a = PlayerId(1);
        let b = PlayerId(2);
        assert!(rl.check(a, RateKind::Chat, 100).is_ok());
        assert!(rl.check(a, RateKind::Chat, 200).is_ok());
        assert!(rl.check(a, RateKind::Chat, 300).is_err());
        assert!(rl.check(b, RateKind::Chat, 300).is_ok());
        assert!(rl.check(a, RateKind::Chat, 1_100).is_ok());

        assert!(rl.check(a, RateKind::Command, 100).is_ok());
        assert!(rl.check(a, RateKind::Command, 200).is_err());
        assert!(rl.check(b, RateKind::Command, 200).is_ok());
        assert!(rl.check(a, RateKind::Command, 600).is_ok());
    }
}
