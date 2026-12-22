//! 村民命令（编号 26）的编解码。

use super::command::AuthorityCommand;
use super::command_codec::{put_pos, read_pos};
use anyhow::{bail, ensure, Result};

/// 货单条目名的字节上限。
const MAX_OFFER: usize = 64;

impl AuthorityCommand {
    pub(super) fn encode_village(&self) -> Result<Vec<u8>> {
        let Self::Village {
            op,
            id,
            pos_mm,
            offer,
        } = self
        else {
            bail!("not a village command");
        };
        ensure!(offer.len() <= MAX_OFFER, "offer id too long");
        let mut out = vec![26, *op];
        out.extend_from_slice(&id.to_le_bytes());
        put_pos(&mut out, pos_mm);
        out.extend_from_slice(offer.as_bytes());
        Ok(out)
    }

    pub(super) fn decode_village(input: &[u8]) -> Result<Self> {
        ensure!(
            (21..=21 + MAX_OFFER).contains(&input.len()) && input[0] <= 2,
            "bad village command"
        );
        Ok(Self::Village {
            op: input[0],
            id: u64::from_le_bytes(input[1..9].try_into()?),
            pos_mm: read_pos(&input[9..21])?,
            offer: std::str::from_utf8(&input[21..])?.to_owned(),
        })
    }
}
