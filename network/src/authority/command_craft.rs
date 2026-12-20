//! 合成与背包类命令的规范小端编码：取成品（13）、清合成格（14）、丢出（15）、创造取物（16），均为定长。
//!
//! | 标签 | 内容 |
//! | --- | --- |
//! | 13 | `u8` 边长 · `u8` 方式 |
//! | 14 | 无 |
//! | 15 | `u8` 来源 · `u32` 件数 · `u16` 水平角 · `u16` 俯仰角 |
//! | 16 | `u32` 物品表序号 · `u8` 按键 |
//!
//! 标签 3（使用方块）另有一个可选的末尾字节“放置环境”，见 `command_codec`。

use super::command::AuthorityCommand;
use anyhow::{bail, ensure, Result};

impl AuthorityCommand {
    /// 只在合成与背包类命令上调用：编码为带标签的定长载荷。
    pub(super) fn encode_craft(&self) -> Vec<u8> {
        match self {
            Self::Craft { dim, mode } => vec![13, *dim, *mode],
            Self::GridClear => vec![14],
            Self::Throw { from, count, aim } => {
                let mut out = vec![15, *from];
                out.extend_from_slice(&count.to_le_bytes());
                out.extend_from_slice(&aim[0].to_le_bytes());
                out.extend_from_slice(&aim[1].to_le_bytes());
                out
            }
            Self::Palette { item, button } => {
                let mut out = vec![16];
                out.extend_from_slice(&item.to_le_bytes());
                out.push(*button);
                out
            }
            _ => Vec::new(),
        }
    }

    /// 解码标签 13 至 16 的载荷（不含标签），拒绝长度不符。
    pub(super) fn decode_craft(tag: u8, input: &[u8]) -> Result<Self> {
        match tag {
            13 => {
                ensure!(input.len() == 2, "bad craft command length");
                Ok(Self::Craft {
                    dim: input[0],
                    mode: input[1],
                })
            }
            14 => {
                ensure!(input.is_empty(), "bad grid clear command length");
                Ok(Self::GridClear)
            }
            15 => {
                ensure!(input.len() == 9, "bad throw command length");
                Ok(Self::Throw {
                    from: input[0],
                    count: u32::from_le_bytes(input[1..5].try_into()?),
                    aim: [
                        u16::from_le_bytes(input[5..7].try_into()?),
                        u16::from_le_bytes(input[7..9].try_into()?),
                    ],
                })
            }
            16 => {
                ensure!(input.len() == 5, "bad palette command length");
                Ok(Self::Palette {
                    item: u32::from_le_bytes(input[0..4].try_into()?),
                    button: input[4],
                })
            }
            other => bail!("unknown craft command tag {other}"),
        }
    }
}
