//! 进食、开门、睡觉与重生的命令映射：主线程的 [`SessionCmd`] 到线上的 [`AuthorityCommand`]。

use crate::{AuthorityCommand, SessionCmd};

impl SessionCmd {
    /// 只在进食、开门、睡觉、重生四种命令上调用，其余原样给出一条不会被服务端接受的占位。
    pub(crate) fn life_authority(self) -> AuthorityCommand {
        match self {
            Self::Eat { slot } => AuthorityCommand::Eat { slot },
            // 区块修订 0 表示不核对：客户端预测的门状态本身就是权威回执要核对的对象。
            Self::Door { lower } => AuthorityCommand::Door {
                lower,
                expect_chunk_rev: 0,
            },
            Self::Sleep { bed } => AuthorityCommand::Sleep { bed },
            Self::Respawn => AuthorityCommand::Respawn,
            other => other.into_authority(),
        }
    }
}
