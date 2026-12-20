//! 背包同步查询（`MWK1`）：客户端按票据取回自己当前模式的服务端权威背包。
//!
//! 背包编码用 `mw-player-store` 的公开线上格式，物品以稳定物品键表示。本层只搬运字节，
//! 解码由持有物品表的客户端完成。回复固定为 `revision u64 · mode u8 · 长度 u32 · 背包字节`。

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{ensure, Context, Result};
use mw_mod_player::Mode;
use mw_player_store::{encode_inv, MAX_INV_BYTES};
use mw_session::PlayerId;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const INV_REQUEST: &[u8; 4] = b"MWK1";

/// 某玩家在某一玩家修订下的背包快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvSnapshot {
    /// 玩家私有状态的修订，与背包命令的 `expect_rev` 同一计数。
    pub revision: u64,
    /// 背包所属模式：`true` 为创造。
    pub creative: bool,
    /// [`mw_player_store::encode_inv`] 的输出。
    pub data: Vec<u8>,
}

impl InvSnapshot {
    /// 编码为规范小端字节。
    pub fn encode(&self) -> Result<Vec<u8>> {
        ensure!(self.data.len() <= MAX_INV_BYTES, "inventory too large");
        let mut out = Vec::with_capacity(13 + self.data.len());
        out.extend_from_slice(&self.revision.to_le_bytes());
        out.push(u8::from(self.creative));
        out.extend_from_slice(&(self.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.data);
        Ok(out)
    }

    /// 解码并拒绝超长、截断和多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 13, "truncated inventory header");
        let revision = u64::from_le_bytes(bytes[0..8].try_into()?);
        let creative = match bytes[8] {
            0 => false,
            1 => true,
            _ => anyhow::bail!("invalid inventory mode"),
        };
        let len = u32::from_le_bytes(bytes[9..13].try_into()?) as usize;
        ensure!(len <= MAX_INV_BYTES, "inventory too large");
        ensure!(bytes.len() == 13 + len, "invalid inventory length");
        Ok(Self {
            revision,
            creative,
            data: bytes[13..].to_vec(),
        })
    }

    /// 从回复流读出一份快照。长度先于分配被限制。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut header = [0u8; 13];
        reader.read_exact(&mut header).await?;
        let len = u32::from_le_bytes(header[9..13].try_into()?) as usize;
        ensure!(len <= MAX_INV_BYTES, "inventory too large");
        let mut bytes = Vec::with_capacity(13 + len);
        bytes.extend_from_slice(&header);
        bytes.resize(13 + len, 0);
        reader.read_exact(&mut bytes[13..]).await?;
        Self::decode(&bytes)
    }
}

/// 在模拟线程上读取玩家当前模式的背包。玩家不在场时没有快照。
pub(super) fn snapshot(st: &AuthorityState, player: PlayerId) -> Result<InvSnapshot> {
    let core = st
        .players
        .state
        .core(player.0)
        .context("player not present")?;
    let data = encode_inv(st.players.registry(), core.active())
        .map_err(|e| anyhow::anyhow!("encode inventory: {e}"))?;
    Ok(InvSnapshot {
        revision: st.players.state.rev(player.0),
        creative: core.mode == Mode::Creative,
        data,
    })
}

impl AuthorityService {
    pub(crate) async fn respond_inv(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::InvQuery { ticket, reply })?;
        rx.await.context("authority stopped")??.encode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trips_and_rejects_bad_lengths() {
        let snap = InvSnapshot {
            revision: 9,
            creative: true,
            data: vec![1, 2, 3],
        };
        let bytes = snap.encode().unwrap();
        assert_eq!(InvSnapshot::decode(&bytes).unwrap(), snap);
        assert!(InvSnapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(InvSnapshot::decode(&extra).is_err());
        let mut bad_mode = bytes;
        bad_mode[8] = 2;
        assert!(InvSnapshot::decode(&bad_mode).is_err());
    }
}
