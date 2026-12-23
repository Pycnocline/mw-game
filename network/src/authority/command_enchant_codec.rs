//! 铭刻附魔权威命令 `EnchantCmd` 的规范小端编码与解码。

use super::command::MAX_CMD_LEN;
use super::command_codec::{put_pos, read_pos};
use super::command_enchant::{EnchantCmd, TAG};
use anyhow::{bail, ensure, Context, Result};

const MAX_ENTRY_ID_LEN: usize = 64;

fn put_id(out: &mut Vec<u8>, id: &str) -> Result<()> {
    ensure!(
        !id.is_empty() && id.len() <= MAX_ENTRY_ID_LEN,
        "bad enchant entry id length"
    );
    out.push(id.len() as u8);
    out.extend_from_slice(id.as_bytes());
    Ok(())
}

fn read_id(input: &[u8]) -> Result<String> {
    ensure!(!input.is_empty(), "truncated enchant entry id");
    let len = input[0] as usize;
    ensure!(
        len > 0 && len <= MAX_ENTRY_ID_LEN && input.len() == 1 + len,
        "bad enchant entry id length"
    );
    let id = std::str::from_utf8(&input[1..]).context("invalid enchant entry id utf8")?;
    Ok(id.to_owned())
}

pub(super) fn encode(cmd: &EnchantCmd) -> Result<Vec<u8>> {
    let mut out = vec![TAG];
    match cmd {
        EnchantCmd::Inscribe {
            table_pos,
            slot,
            route_index,
        } => {
            out.push(0);
            put_pos(&mut out, table_pos);
            out.extend_from_slice(&slot.to_le_bytes());
            out.push(*route_index);
        }
        EnchantCmd::Retune { table_pos } => {
            out.push(1);
            put_pos(&mut out, table_pos);
        }
        EnchantCmd::Transfer {
            forge_pos,
            dst_slot,
            src_slot,
            entry_id,
        } => {
            out.push(2);
            put_pos(&mut out, forge_pos);
            out.extend_from_slice(&dst_slot.to_le_bytes());
            out.extend_from_slice(&src_slot.to_le_bytes());
            put_id(&mut out, entry_id)?;
        }
        EnchantCmd::Upgrade {
            forge_pos,
            dst_slot,
            src_slot,
            entry_id,
        } => {
            out.push(3);
            put_pos(&mut out, forge_pos);
            out.extend_from_slice(&dst_slot.to_le_bytes());
            out.extend_from_slice(&src_slot.to_le_bytes());
            put_id(&mut out, entry_id)?;
        }
        EnchantCmd::Imprint {
            forge_pos,
            src_slot,
            entry_id,
        } => {
            out.push(4);
            put_pos(&mut out, forge_pos);
            out.extend_from_slice(&src_slot.to_le_bytes());
            put_id(&mut out, entry_id)?;
        }
        EnchantCmd::Cleanse {
            basin_pos,
            slot,
            entry_id,
        } => {
            out.push(5);
            put_pos(&mut out, basin_pos);
            out.extend_from_slice(&slot.to_le_bytes());
            put_id(&mut out, entry_id)?;
        }
        EnchantCmd::Extract {
            basin_pos,
            src_slot,
            entry_id,
        } => {
            out.push(6);
            put_pos(&mut out, basin_pos);
            out.extend_from_slice(&src_slot.to_le_bytes());
            put_id(&mut out, entry_id)?;
        }
    }
    ensure!(out.len() <= MAX_CMD_LEN, "enchant command too large");
    Ok(out)
}

pub(super) fn decode(input: &[u8]) -> Result<EnchantCmd> {
    ensure!(input.len() >= 13, "truncated enchant command");
    let kind = input[0];
    let pos = read_pos(&input[1..13])?;
    let rest = &input[13..];
    match kind {
        0 => {
            ensure!(rest.len() == 3, "bad inscribe length");
            Ok(EnchantCmd::Inscribe {
                table_pos: pos,
                slot: u16::from_le_bytes(rest[0..2].try_into()?),
                route_index: rest[2],
            })
        }
        1 => {
            ensure!(rest.is_empty(), "bad retune length");
            Ok(EnchantCmd::Retune { table_pos: pos })
        }
        2 | 3 => {
            ensure!(rest.len() > 4, "bad fuse length");
            let dst_slot = u16::from_le_bytes(rest[0..2].try_into()?);
            let src_slot = u16::from_le_bytes(rest[2..4].try_into()?);
            let entry_id = read_id(&rest[4..])?;
            Ok(if kind == 2 {
                EnchantCmd::Transfer {
                    forge_pos: pos,
                    dst_slot,
                    src_slot,
                    entry_id,
                }
            } else {
                EnchantCmd::Upgrade {
                    forge_pos: pos,
                    dst_slot,
                    src_slot,
                    entry_id,
                }
            })
        }
        4..=6 => {
            ensure!(rest.len() > 2, "bad enchant slot+id length");
            let slot = u16::from_le_bytes(rest[0..2].try_into()?);
            let entry_id = read_id(&rest[2..])?;
            Ok(match kind {
                4 => EnchantCmd::Imprint {
                    forge_pos: pos,
                    src_slot: slot,
                    entry_id,
                },
                5 => EnchantCmd::Cleanse {
                    basin_pos: pos,
                    slot,
                    entry_id,
                },
                _ => EnchantCmd::Extract {
                    basin_pos: pos,
                    src_slot: slot,
                    entry_id,
                },
            })
        }
        other => bail!("unknown enchant kind {other}"),
    }
}
