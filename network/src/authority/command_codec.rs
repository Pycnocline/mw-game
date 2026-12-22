//! 权威命令的规范小端编码与解码；枚举定义与回执见 `command.rs`。

use super::command::{AuthorityCommand, LOOK_NONE, MAX_CMD_LEN};
use anyhow::{bail, ensure, Context, Result};

pub(super) fn put_pos(out: &mut Vec<u8>, pos: &[i32; 3]) {
    for coord in pos {
        out.extend_from_slice(&coord.to_le_bytes());
    }
}

pub(super) fn read_pos(input: &[u8]) -> Result<[i32; 3]> {
    Ok([
        i32::from_le_bytes(input[0..4].try_into()?),
        i32::from_le_bytes(input[4..8].try_into()?),
        i32::from_le_bytes(input[8..12].try_into()?),
    ])
}

impl AuthorityCommand {
    /// 编码为规范小端载荷字节。
    pub fn encode(&self) -> Result<Vec<u8>> {
        match self {
            Self::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            } => {
                let mut out = vec![5, *kind];
                out.extend_from_slice(&slot.to_le_bytes());
                out.extend_from_slice(&slot2.to_le_bytes());
                out.push(*button);
                out.extend_from_slice(&expect_rev.to_le_bytes());
                Ok(out)
            }
            Self::Break {
                pos,
                face,
                expect_chunk_rev,
            } => {
                let mut out = vec![2];
                put_pos(&mut out, pos);
                out.push(*face);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                Ok(out)
            }
            Self::Use {
                pos,
                face,
                hand,
                look,
                expect_chunk_rev,
            } => {
                let mut out = vec![3];
                put_pos(&mut out, pos);
                out.extend_from_slice(&[*face, *hand]);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                // 不带环境时仍是旧的 22 字节；带环境才在末尾追加一个字节。
                if *look != LOOK_NONE {
                    out.push(*look);
                }
                Ok(out)
            }
            Self::Pickup {
                drop_id,
                expect_drop_rev,
            } => {
                let mut out = vec![4];
                out.extend_from_slice(&drop_id.to_le_bytes());
                out.extend_from_slice(&expect_drop_rev.to_le_bytes());
                Ok(out)
            }
            Self::Container {
                pos,
                kind,
                slot,
                count,
                expect_rev,
            } => {
                let mut out = vec![6];
                put_pos(&mut out, pos);
                out.push(*kind);
                out.extend_from_slice(&slot.to_le_bytes());
                out.extend_from_slice(&count.to_le_bytes());
                out.extend_from_slice(&expect_rev.to_le_bytes());
                Ok(out)
            }
            Self::Attack { actor_id } => {
                let mut out = vec![7];
                out.extend_from_slice(&actor_id.to_le_bytes());
                Ok(out)
            }
            Self::Boat { op, id, pos_mm } => {
                let mut out = vec![21, *op];
                out.extend_from_slice(&id.to_le_bytes());
                put_pos(&mut out, pos_mm);
                Ok(out)
            }
            Self::Village { .. } => self.encode_village(),
            Self::Vehicle { op, id, pos } => {
                let mut out = vec![24, *op];
                out.extend_from_slice(&id.to_le_bytes());
                put_pos(&mut out, pos);
                Ok(out)
            }
            Self::Deck(edit) => Ok(super::command_deck::encode(edit)),
            Self::FeedHound { actor_id } => {
                let mut out = vec![9];
                out.extend_from_slice(&actor_id.to_le_bytes());
                Ok(out)
            }
            Self::Eat { .. } | Self::Door { .. } | Self::Sleep { .. } | Self::Respawn => {
                Ok(self.encode_life())
            }
            Self::Craft { .. } | Self::GridClear | Self::Throw { .. } | Self::Palette { .. } => {
                Ok(self.encode_craft())
            }
            Self::Interact { pos } => {
                let mut out = vec![8];
                put_pos(&mut out, pos);
                Ok(out)
            }
            Self::Area { corners, sneak } => Ok(super::area::encode_command(corners, *sneak)),
            Self::Chip { pos, from } => Ok(super::circuit_chip::encode_command(pos, from)),
            Self::Factory { .. } => self.encode_factory(),
            Self::Vault { pos, op } => {
                let mut out = vec![20];
                put_pos(&mut out, pos);
                out.extend(op.encode());
                Ok(out)
            }
            Self::Crew { post, order } => {
                let mut out = vec![22];
                put_pos(&mut out, post);
                out.extend(order.encode());
                Ok(out)
            }
            Self::Intent { .. } => self.encode_intent(),
            Self::PlaceBlock { pos, block } => {
                ensure!(!block.is_empty(), "empty block name");
                let bytes = block.as_bytes();
                let len = u16::try_from(bytes.len()).context("block name too long")?;
                let mut out = Vec::with_capacity(1 + 12 + 2 + bytes.len());
                out.push(1);
                for coord in pos {
                    out.extend_from_slice(&coord.to_le_bytes());
                }
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(bytes);
                ensure!(out.len() <= MAX_CMD_LEN, "command too large");
                Ok(out)
            }
        }
    }

    /// 从规范小端载荷解码命令并拒绝尾部多余字节。
    pub fn decode(mut input: &[u8]) -> Result<Self> {
        ensure!(
            !input.is_empty() && input.len() <= MAX_CMD_LEN,
            "bad command"
        );
        let tag = input[0];
        input = &input[1..];
        match tag {
            1 => {
                ensure!(input.len() >= 14, "truncated place command");
                let x = i32::from_le_bytes(input[0..4].try_into()?);
                let y = i32::from_le_bytes(input[4..8].try_into()?);
                let z = i32::from_le_bytes(input[8..12].try_into()?);
                let len = u16::from_le_bytes(input[12..14].try_into()?) as usize;
                input = &input[14..];
                ensure!(input.len() == len, "bad block name length");
                let block = std::str::from_utf8(input)
                    .context("invalid block utf8")?
                    .to_owned();
                ensure!(!block.is_empty(), "empty block name");
                ensure!(
                    !block.chars().any(char::is_whitespace),
                    "whitespace in block name"
                );
                Ok(Self::PlaceBlock {
                    pos: [x, y, z],
                    block,
                })
            }
            2 => {
                ensure!(input.len() == 21, "bad break command length");
                Ok(Self::Break {
                    pos: read_pos(input)?,
                    face: input[12],
                    expect_chunk_rev: u64::from_le_bytes(input[13..21].try_into()?),
                })
            }
            3 => {
                ensure!(matches!(input.len(), 22 | 23), "bad use command length");
                // 第 23 个字节是放置环境；写成“不带环境”的值属于非规范编码，拒绝。
                let look = input.get(22).copied().unwrap_or(LOOK_NONE);
                ensure!(
                    input.len() == 22 || look != LOOK_NONE,
                    "non-canonical use command"
                );
                Ok(Self::Use {
                    pos: read_pos(input)?,
                    face: input[12],
                    hand: input[13],
                    look,
                    expect_chunk_rev: u64::from_le_bytes(input[14..22].try_into()?),
                })
            }
            4 => {
                ensure!(input.len() == 16, "bad pickup command length");
                Ok(Self::Pickup {
                    drop_id: u64::from_le_bytes(input[0..8].try_into()?),
                    expect_drop_rev: u64::from_le_bytes(input[8..16].try_into()?),
                })
            }
            5 => {
                ensure!(input.len() == 14, "bad inventory command length");
                Ok(Self::Inv {
                    kind: input[0],
                    slot: u16::from_le_bytes(input[1..3].try_into()?),
                    slot2: u16::from_le_bytes(input[3..5].try_into()?),
                    button: input[5],
                    expect_rev: u64::from_le_bytes(input[6..14].try_into()?),
                })
            }
            6 => {
                ensure!(input.len() == 27, "bad container command length");
                Ok(Self::Container {
                    pos: read_pos(input)?,
                    kind: input[12],
                    slot: u16::from_le_bytes(input[13..15].try_into()?),
                    count: u32::from_le_bytes(input[15..19].try_into()?),
                    expect_rev: u64::from_le_bytes(input[19..27].try_into()?),
                })
            }
            7 => {
                ensure!(input.len() == 8, "bad attack command length");
                Ok(Self::Attack {
                    actor_id: u64::from_le_bytes(input.try_into()?),
                })
            }
            8 => {
                ensure!(input.len() == 12, "bad interact command length");
                Ok(Self::Interact {
                    pos: read_pos(input)?,
                })
            }
            9 => {
                ensure!(input.len() == 8, "bad feed command length");
                Ok(Self::FeedHound {
                    actor_id: u64::from_le_bytes(input.try_into()?),
                })
            }
            10..=12 | 17 => Self::decode_life(tag, input),
            13..=16 => Self::decode_craft(tag, input),
            18 => Self::decode_factory(input),
            19 => Self::decode_intent(input),
            20 => {
                ensure!(input.len() > 12, "truncated vault command");
                Ok(Self::Vault {
                    pos: read_pos(&input[..12])?,
                    op: mw_vault_host::VaultOp::decode(&input[12..]).map_err(anyhow::Error::msg)?,
                })
            }
            21 => {
                ensure!(input.len() == 21 && input[0] <= 5, "bad boat command");
                Ok(Self::Boat {
                    op: input[0],
                    id: u64::from_le_bytes(input[1..9].try_into()?),
                    pos_mm: read_pos(&input[9..])?,
                })
            }
            22 => {
                ensure!(input.len() > 12, "truncated crew command");
                Ok(Self::Crew {
                    post: read_pos(&input[..12])?,
                    order: mw_crew::Order::decode(&input[12..]).map_err(anyhow::Error::msg)?,
                })
            }
            24 => {
                ensure!(input.len() == 17 && input[0] <= 4, "bad vehicle command");
                Ok(Self::Vehicle {
                    op: input[0],
                    id: u32::from_le_bytes(input[1..5].try_into()?),
                    pos: read_pos(&input[5..])?,
                })
            }
            super::command_deck::TAG => super::command_deck::decode(input),
            23 => super::circuit_chip::decode_command(input),
            27 => super::area::decode_command(input),
            26 => Self::decode_village(input),
            other => bail!("unknown authority command tag {other}"),
        }
    }
}
