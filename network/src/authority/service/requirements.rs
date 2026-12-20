//! 进服前的必需玩法包清单核对。

use super::AuthorityService;
use crate::authority::handshake::{HandshakeReply, MAX_APPEARANCE_LEN, MAX_HANDSHAKE_LEN};
use anyhow::{ensure, Context, Result};
use mw_runtime::PackRequirements;
use tokio::io::{AsyncRead, AsyncReadExt};

impl AuthorityService {
    /// 核对进服前的必需玩法包清单；纯外观资源包差异不阻断进入，且绝不在此登记在线玩家。
    pub(crate) async fn respond_requirements(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.grants
            .authorize_any(&ticket)
            .context("requirements access denied")?;
        let req_len = reader.read_u32_le().await? as usize;
        ensure!(
            (1..=MAX_HANDSHAKE_LEN).contains(&req_len),
            "invalid handshake requirements length"
        );
        let mut req_bytes = vec![0u8; req_len];
        reader.read_exact(&mut req_bytes).await?;
        let app_len = reader.read_u16_le().await? as usize;
        ensure!(
            app_len <= MAX_APPEARANCE_LEN,
            "appearance pack identifier too long"
        );
        let mut app_bytes = vec![0u8; app_len];
        reader.read_exact(&mut app_bytes).await?;
        let _appearance =
            std::str::from_utf8(&app_bytes).context("invalid appearance pack utf8")?;
        let local = PackRequirements::from_bytes(&req_bytes).map_err(|e| anyhow::anyhow!(e))?;
        let reply = match self.requirements().verify_client(&local) {
            Ok(()) => HandshakeReply::Accepted {
                server: self.requirements().clone(),
            },
            Err(mismatch) => HandshakeReply::Rejected {
                mismatch,
                server: self.requirements().clone(),
            },
        };
        reply.encode()
    }
}
