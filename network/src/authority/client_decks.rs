//! 客户端取附近会动的结构（`MWY1`）。
use super::client::LiveClient;
use super::decks_query::{request_bytes, DeckList, DeckPatch, MAX_DECK_BYTES};
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{Context, Result};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::time::timeout;

async fn read_all(reader: impl AsyncRead + Unpin) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut limited = reader.take(MAX_DECK_BYTES as u64 + 1);
    limited.read_to_end(&mut bytes).await?;
    anyhow::ensure!(bytes.len() <= MAX_DECK_BYTES, "deck reply is too large");
    Ok(bytes)
}

impl LiveClient {
    async fn deck_bytes(&self, mode: Mode, key: Option<(u32, u64)>) -> Result<Vec<u8>> {
        let req = request_bytes(&self.ticket, key);
        let (_, reply) = self.session.request(mode, &req).await?;
        timeout(REQUEST_DEADLINE, read_all(reply))
            .await
            .context("deck request timed out")?
    }

    /// 附近的大环和成形的熔星炉。
    pub async fn fetch_decks(&self, mode: Mode) -> Result<DeckList> {
        DeckList::decode(&self.deck_bytes(mode, None).await?)
    }

    /// 一座大环的方块。`since` 是手里那份的修订，没有为 0。
    pub async fn fetch_deck_blocks(&self, mode: Mode, key: u32, since: u64) -> Result<DeckPatch> {
        DeckPatch::decode(&self.deck_bytes(mode, Some((key, since))).await?)
    }
}
