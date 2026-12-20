//! 生命类命令的规范小端编码：进食（10）、开门（11）、睡觉（12）、重生（17），均为定长。
//!
//! | 标签 | 内容 |
//! | --- | --- |
//! | 10 | `u16` 背包格号 |
//! | 11 | 下半格 3 个 `i32` · `u64` 预期区块修订（0 不核对） |
//! | 12 | 床的 3 个 `i32` |
//! | 17 | 无内容 |

use super::command::AuthorityCommand;
use super::command_codec::{put_pos, read_pos};
use anyhow::{bail, ensure, Result};

impl AuthorityCommand {
    /// 只在生命类命令上调用：编码为带标签的定长载荷。
    pub(super) fn encode_life(&self) -> Vec<u8> {
        match self {
            Self::Eat { slot } => {
                let mut out = vec![10];
                out.extend_from_slice(&slot.to_le_bytes());
                out
            }
            Self::Door {
                lower,
                expect_chunk_rev,
            } => {
                let mut out = vec![11];
                put_pos(&mut out, lower);
                out.extend_from_slice(&expect_chunk_rev.to_le_bytes());
                out
            }
            Self::Sleep { bed } => {
                let mut out = vec![12];
                put_pos(&mut out, bed);
                out
            }
            Self::Respawn => vec![17],
            _ => Vec::new(),
        }
    }

    /// 解码标签 10 至 12 与 17 的载荷（不含标签），拒绝长度不符。
    pub(super) fn decode_life(tag: u8, input: &[u8]) -> Result<Self> {
        match tag {
            10 => {
                ensure!(input.len() == 2, "bad eat command length");
                Ok(Self::Eat {
                    slot: u16::from_le_bytes(input.try_into()?),
                })
            }
            11 => {
                ensure!(input.len() == 20, "bad door command length");
                Ok(Self::Door {
                    lower: read_pos(input)?,
                    expect_chunk_rev: u64::from_le_bytes(input[12..20].try_into()?),
                })
            }
            12 => {
                ensure!(input.len() == 12, "bad sleep command length");
                Ok(Self::Sleep {
                    bed: read_pos(input)?,
                })
            }
            17 => {
                ensure!(input.is_empty(), "bad respawn command length");
                Ok(Self::Respawn)
            }
            other => bail!("unknown life command tag {other}"),
        }
    }
}
