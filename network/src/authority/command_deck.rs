//! 在附着空间里挖放的命令编码。

use super::command::AuthorityCommand;
use super::command_codec::{put_pos, read_pos};
use anyhow::{bail, ensure, Result};
use mw_fleet::DeckEdit;

/// 命令编号，见 `command_codec`。
pub(super) const TAG: u8 = 25;
/// 编号之后的长度：空间、格子、面、做什么、手、放置环境。
const LEN: usize = 4 + 12 + 4;

pub(super) fn encode(edit: &DeckEdit) -> Vec<u8> {
    let mut out = vec![TAG];
    out.extend_from_slice(&edit.space.to_le_bytes());
    put_pos(&mut out, &edit.pos);
    let (hand, look) = edit.put.unwrap_or_default();
    out.extend_from_slice(&[edit.face, u8::from(edit.put.is_some()), hand, look]);
    out
}

pub(super) fn decode(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() == LEN, "bad deck command");
    let put = match input[17..] {
        [0, 0, 0] => None,
        [1, hand @ 0..=1, look] => Some((hand, look)),
        _ => bail!("bad deck command"),
    };
    Ok(AuthorityCommand::Deck(DeckEdit {
        space: u32::from_le_bytes(input[..4].try_into()?),
        pos: read_pos(&input[4..16])?,
        face: input[16],
        put,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_kinds_survive_the_round_trip_and_bad_bytes_are_refused() -> Result<()> {
        for put in [None, Some((1, 9))] {
            let cmd = AuthorityCommand::Deck(DeckEdit {
                space: 7,
                pos: [-3, 70, 12],
                face: 2,
                put,
            });
            let bytes = cmd.encode()?;
            assert_eq!(AuthorityCommand::decode(&bytes)?, cmd);
            assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
        }
        let odd = [&encode(&DeckEdit::default())[..20], &[1]].concat();
        assert!(AuthorityCommand::decode(&odd).is_err());
        Ok(())
    }
}
