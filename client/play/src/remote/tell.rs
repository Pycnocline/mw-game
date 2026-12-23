//! 每条联机命令的结论怎么告诉玩家。

use super::RemoteCmd;

/// 命令的结论要不要告诉玩家。背包与拾取没有画面预测，抢拾失败很常见，所以默认不打扰。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tell {
    /// 成败都不提示，以服务端回来的背包为准。
    Quiet,
    /// 被拒时提示原因。
    Fail,
    /// 被拒时提示原因；成功时提示已睡下、重生点已绑到这张床。
    Slept,
    /// 被拒时提示原因，并让本机重新允许按键重试；成功时收起死亡画面。
    Respawn,
    /// 名单切换由服务端确认，客户端不预测箱内样品。
    VacuumCard,
    /// 上船：被拒时提示原因并让本机下来。
    Board,
    /// 使用方块（工厂命令）：被拒时不提示；成功时按回执里的编码提示结果。
    Use,
}

impl RemoteCmd {
    /// 这条命令的结论怎么告诉玩家。
    pub fn tell(&self) -> Tell {
        match self {
            Self::Eat { .. }
            | Self::Door { .. }
            | Self::ToolUse { .. }
            | Self::CutFace { .. }
            | Self::Bucket { .. }
            | Self::Interact { .. }
            | Self::Chip { .. }
            | Self::Casting { .. } => Tell::Fail,
            // 成不成服务端都发一条话，本机不再另提示。
            Self::Area(..) => Tell::Quiet,
            Self::Sleep { .. } => Tell::Slept,
            Self::Boat { op: 1, .. } => Tell::Board,
            Self::Boat {
                op: 0 | 3 | 4 | 5, ..
            } => Tell::Fail,
            Self::Village { .. } => Tell::Fail,
            Self::VacuumCard { .. } => Tell::VacuumCard,
            Self::Respawn => Tell::Respawn,
            _ => Tell::Quiet,
        }
    }
}
