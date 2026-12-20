//! 玩家换维与入场的交接记录：先写日志，再改玩家状态与维度门禁，重连时恢复所在维度。
//!
//! 两类记录都以“玩家稳定修订”为判据，写在服务端命令账本里：
//! - `authority:player-admit`：新玩家入场的出生点（提交前 0、提交后 1，载荷为三个 `f64`）。
//! - `authority:player-dimension`：换维（提交前后为玩家稳定修订加一）。载荷版本 2：
//!   `1`、是否带离开位置（0/1）、可选的三个 `f64` 位置、新维度标识文本；版本 1 只有标识文本。

use super::handoff::{AppliedOp, Ledger};
use super::state::AuthorityState;
use anyhow::{Context, Result};
use mw_journal::{DomainStage, Handoff};
use mw_session::{Digest, OpId, PlayerId};
use mw_worldgen::dimension::DimensionId;

/// 新玩家入场记录的域名。
pub(super) const ADMIT_DOMAIN: &str = "authority:player-admit";
/// 换维记录的域名。
pub(super) const DIM_DOMAIN: &str = "authority:player-dimension";

impl AuthorityState {
    /// 新玩家入场前写日志。没有日志（测试宿主）时放行。
    pub(super) fn log_admit(&mut self, player: PlayerId, now: u64, spawn: [f64; 3]) -> Result<()> {
        let stage: Vec<u8> = spawn
            .iter()
            .flat_map(|v| v.to_bits().to_le_bytes())
            .collect();
        self.log_applied(&AppliedOp {
            player: player.0,
            op: 0,
            now_ms: now,
            ledger: Ledger::Server,
            digest: Digest(0),
            handoff: Handoff::None,
            pre: vec![(ADMIT_DOMAIN.to_owned(), 0)],
            domains: vec![DomainStage {
                name: ADMIT_DOMAIN.to_owned(),
                post_rev: 1,
                stage,
            }],
            receipt: &[],
        })
        .map(|_| ())
    }

    /// 换维先落日志。`leave` 是离开原维度时的脚底位置。`receipt` 为空表示没有会话回执要
    /// 重建（登录时的回退）。
    pub(super) fn log_dimension(
        &mut self,
        who: (PlayerId, OpId, u64, Digest),
        dim: &str,
        leave: Option<[f64; 3]>,
        receipt: &[u8],
    ) -> Result<super::handoff_hook::Logged> {
        let pre = self.players.stable_rev(who.0);
        let part = super::handoff_hook::Part {
            name: DIM_DOMAIN.to_owned(),
            pre,
            post: pre + 1,
            stage: dim_stage(dim, leave),
        };
        self.log_parts(Ledger::Server, who, Handoff::None, vec![part], receipt)
    }

    /// 登录握手时恢复玩家上次所在的维度。该维度当前未挂载（或存档里的标识已无效）时，
    /// 回到主维度并把这次回退写进日志，保证分片与门禁一致。
    pub(super) fn restore_dimension(&mut self, player: PlayerId, ticket: &[u8; 32]) -> Result<()> {
        let now = self.started.elapsed().as_millis() as u64;
        self.ensure_player(player, ticket, now)?;
        let stored = self.players.dimension(player).to_owned();
        if stored == mw_player_store::MAIN_DIMENSION {
            return Ok(());
        }
        let restored = DimensionId::parse(&stored)
            .ok()
            .is_some_and(|id| self.dims.restore(player, id));
        if !restored && self.dims.current(player).dim.as_str() != stored {
            let who = (player, OpId(0), now, Digest(0));
            self.log_dimension(who, mw_player_store::MAIN_DIMENSION, None, &[])
                .context("dimension fallback")?;
            self.players
                .set_dimension(player, mw_player_store::MAIN_DIMENSION);
        }
        Ok(())
    }
}

/// 换维记录的载荷（版本 2）。
fn dim_stage(dim: &str, leave: Option<[f64; 3]>) -> Vec<u8> {
    let mut out = vec![1, u8::from(leave.is_some())];
    for v in leave.into_iter().flatten() {
        out.extend(v.to_bits().to_le_bytes());
    }
    out.extend_from_slice(dim.as_bytes());
    out
}

/// 解出换维记录：新维度标识与离开位置。兼容只有标识文本的版本 1。
pub(super) fn parse_dim_stage(stage: &[u8]) -> Result<(&str, Option<[f64; 3]>)> {
    fn text(b: &[u8]) -> Result<&str> {
        std::str::from_utf8(b).context("dimension name")
    }
    if stage.first() != Some(&1) {
        return Ok((text(stage)?, None));
    }
    let (flag, rest) = stage[1..].split_first().context("dimension record")?;
    if *flag == 0 {
        return Ok((text(rest)?, None));
    }
    let (pos, name) = rest.split_at_checked(24).context("dimension record")?;
    let mut at = [0.0; 3];
    for (v, b) in at.iter_mut().zip(pos.chunks_exact(8)) {
        *v = f64::from_bits(u64::from_le_bytes(b.try_into()?));
    }
    Ok((text(name)?, Some(at)))
}
