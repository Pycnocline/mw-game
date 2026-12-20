//! 工厂窗口命令（标签 18）的规范小端编码。
//!
//! | 标签 | 内容 |
//! | --- | --- |
//! | 18 | `u8` 种类 · 3×`i32` 机器坐标 · `u64` 预期工厂修订 · `u32` 件数 · `u16` 物品名长度 · 物品名 |

use super::command::AuthorityCommand;
use anyhow::{bail, ensure, Result};

/// 物品名长度上限，与稳定名称的实际长度相比绰绰有余。
const MAX_NAME: usize = 64;

impl AuthorityCommand {
    /// 只在工厂窗口命令上调用：编码为带标签的载荷。
    pub(super) fn encode_factory(&self) -> Result<Vec<u8>> {
        let Self::Factory {
            pos,
            kind,
            item,
            count,
            expect_rev,
        } = self
        else {
            bail!("not a factory command");
        };
        ensure!(
            !item.is_empty() && item.len() <= MAX_NAME,
            "bad factory item name"
        );
        let mut out = vec![18, *kind];
        super::command_codec::put_pos(&mut out, pos);
        out.extend_from_slice(&expect_rev.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&(item.len() as u16).to_le_bytes());
        out.extend_from_slice(item.as_bytes());
        Ok(out)
    }

    /// 解码标签 18 的载荷（不含标签），拒绝长度不符、未知种类与空件数。
    pub(super) fn decode_factory(input: &[u8]) -> Result<Self> {
        ensure!(
            input.len() >= 1 + 12 + 8 + 4 + 2,
            "truncated factory command"
        );
        let kind = input[0];
        ensure!(
            mw_mod_factory::Kind::from_code(kind).is_some(),
            "unknown factory kind"
        );
        let pos = super::command_codec::read_pos(&input[1..13])?;
        let expect_rev = u64::from_le_bytes(input[13..21].try_into()?);
        let count = u32::from_le_bytes(input[21..25].try_into()?);
        ensure!(count > 0, "empty factory count");
        let len = usize::from(u16::from_le_bytes(input[25..27].try_into()?));
        ensure!(
            len > 0 && len <= MAX_NAME && input.len() == 27 + len,
            "bad factory item length"
        );
        let item = String::from_utf8(input[27..].to_vec())?;
        Ok(Self::Factory {
            pos,
            kind,
            item,
            count,
            expect_rev,
        })
    }
}
