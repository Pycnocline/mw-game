//! 实时权威命令与回执的规范编码与解码。所有内容标识均为稳定名称。

use anyhow::{bail, ensure, Context, Result};
use mw_world::ChunkPos;

pub(crate) const CMD_REQUEST: &[u8; 4] = b"MWC1";
pub(crate) const MAX_CMD_LEN: usize = 4096;

/// 客户端可提交至实时权威服务端的写操作命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthorityCommand {
    /// 在指定世界方块坐标放置稳定名称对应的方块。
    PlaceBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
        /// 稳定方块名称（例如 `"base:stone"`）。
        block: String,
    },
    /// 背包槽位操作，只作用于发令玩家自己的服务端背包。
    ///
    /// `kind`：0 点选、1 拖放、2 快速移动、3 选中快捷栏。`expect_rev` 为客户端所见的玩家修订，
    /// 与服务端不符则整条拒绝，0 表示不核对。
    Inv {
        /// 操作种类。
        kind: u8,
        /// 主格号。
        slot: u16,
        /// 副格号，仅拖放用。
        slot2: u16,
        /// 按键。
        button: u8,
        /// 客户端预期的玩家修订。
        expect_rev: u64,
    },
    /// 挖掘方块。工具取服务端权威手持，不收客户端槽号。
    ///
    /// `expect_chunk_rev` 是客户端所见的目标区块修订，与服务端不符则整条拒绝，0 表示不核对。
    Break {
        /// 被挖方块的世界坐标。
        pos: [i32; 3],
        /// 命中面：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
        face: u8,
        /// 客户端预期的目标区块修订。
        expect_chunk_rev: u64,
    },
    /// 使用方块：放置手持方块、开门。`pos` 是被点击的方块，放置位置为其 `face` 面的相邻格。
    Use {
        /// 被点击方块的世界坐标。
        pos: [i32; 3],
        /// 命中面，编号同 [`Self::Break`]。
        face: u8,
        /// 使用的手，目前只有 0（主手）。
        hand: u8,
        /// 客户端预期的目标区块修订，0 表示不核对。
        expect_chunk_rev: u64,
    },
    /// 拾取地面掉落堆。目标区块由服务端按掉落所在位置判定。
    Pickup {
        /// 掉落编号。
        drop_id: u64,
        /// 客户端预期的掉落域修订，0 表示不核对。
        expect_drop_rev: u64,
    },
}

fn chunk_of_block(pos: &[i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|c| c.div_euclid(mw_world::CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

fn put_pos(out: &mut Vec<u8>, pos: &[i32; 3]) {
    for coord in pos {
        out.extend_from_slice(&coord.to_le_bytes());
    }
}

fn read_pos(input: &[u8]) -> Result<[i32; 3]> {
    Ok([
        i32::from_le_bytes(input[0..4].try_into()?),
        i32::from_le_bytes(input[4..8].try_into()?),
        i32::from_le_bytes(input[8..12].try_into()?),
    ])
}

impl AuthorityCommand {
    /// 返回该命令作用的目标区块坐标，供服务端鉴权校验。
    pub fn chunk_pos(&self) -> ChunkPos {
        match self {
            // 背包与拾取在命令里没有坐标：拾取的区块由服务端按掉落位置判定。
            Self::Inv { .. } | Self::Pickup { .. } => ChunkPos::new(0, 0, 0),
            Self::PlaceBlock { pos, .. } | Self::Break { pos, .. } | Self::Use { pos, .. } => {
                chunk_of_block(pos)
            }
        }
    }

    /// 回执里的目标区块是否与本命令相符。拾取的区块只有服务端知道，客户端不核对。
    pub fn receipt_target_ok(&self, chunk: ChunkPos) -> bool {
        matches!(self, Self::Pickup { .. }) || chunk == self.chunk_pos()
    }

    /// 需要区块写权限的目标区块；只改自己背包的命令没有。
    pub fn grant_chunk(&self) -> Option<ChunkPos> {
        match self {
            Self::Inv { .. } | Self::Pickup { .. } => None,
            Self::PlaceBlock { .. } | Self::Break { .. } | Self::Use { .. } => {
                Some(self.chunk_pos())
            }
        }
    }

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
                expect_chunk_rev,
            } => {
                let mut out = vec![3];
                put_pos(&mut out, pos);
                out.extend_from_slice(&[*face, *hand]);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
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
                ensure!(input.len() == 22, "bad use command length");
                Ok(Self::Use {
                    pos: read_pos(input)?,
                    face: input[12],
                    hand: input[13],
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
            other => bail!("unknown authority command tag {other}"),
        }
    }

    pub(super) fn to_runtime_payload(&self) -> Vec<u8> {
        match self {
            Self::PlaceBlock { pos, block } => {
                format!("place {} {} {} {block}", pos[0], pos[1], pos[2]).into_bytes()
            }
            // 其余命令不经文本载荷，由宿主按各域暂存差量提交。
            _ => Vec::new(),
        }
    }
}

/// 实时权威服务端提交命令后返回的幂等回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandReceipt {
    /// 命令作用的目标区块坐标。
    pub chunk: ChunkPos,
    /// 命令生效时的地形系统修订号。
    pub revision: u64,
    /// 命令生效后的累计放置次数。
    pub placements: u64,
}

impl CommandReceipt {
    /// 编码为 28 字节规范小端序列。
    pub fn encode(self) -> [u8; 28] {
        let mut out = [0u8; 28];
        out[0..4].copy_from_slice(&self.chunk.x.to_le_bytes());
        out[4..8].copy_from_slice(&self.chunk.y.to_le_bytes());
        out[8..12].copy_from_slice(&self.chunk.z.to_le_bytes());
        out[12..20].copy_from_slice(&self.revision.to_le_bytes());
        out[20..28].copy_from_slice(&self.placements.to_le_bytes());
        out
    }

    /// 从 28 字节小端序列解码回执。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; 28] = bytes.try_into().context("invalid command receipt length")?;
        let chunk = ChunkPos::new(
            i32::from_le_bytes(raw[0..4].try_into()?),
            i32::from_le_bytes(raw[4..8].try_into()?),
            i32::from_le_bytes(raw[8..12].try_into()?),
        );
        let revision = u64::from_le_bytes(raw[12..20].try_into()?);
        let placements = u64::from_le_bytes(raw[20..28].try_into()?);
        Ok(Self {
            chunk,
            revision,
            placements,
        })
    }
}
