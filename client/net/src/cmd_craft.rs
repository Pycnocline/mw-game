//! 合成、清格、丢出、创造取物与带朝向放置的命令映射：主线程的 [`SessionCmd`] 到线上的 [`AuthorityCommand`]。

use crate::{AuthorityCommand, SessionCmd};

impl SessionCmd {
    /// 只在这五种命令上调用，其余原样走通用映射。
    pub(crate) fn craft_authority(self) -> AuthorityCommand {
        match self {
            Self::Craft { dim, mode } => AuthorityCommand::Craft { dim, mode },
            Self::GridClear => AuthorityCommand::GridClear,
            Self::Throw { from, count, aim } => AuthorityCommand::Throw { from, count, aim },
            Self::Palette { item, button } => AuthorityCommand::Palette { item, button },
            // 区块修订 0 表示不核对；放置只用主手。
            Self::UseBlock { pos, face, look } => AuthorityCommand::Use {
                pos,
                face,
                hand: 0,
                look,
                expect_chunk_rev: 0,
            },
            other => other.into_authority(),
        }
    }
}
