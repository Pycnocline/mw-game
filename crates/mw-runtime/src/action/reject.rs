//! 域内核对的拒绝原因，一律表示状态未变。

use super::{ResKey, Scope};
use crate::CommandError;
use std::fmt;

/// 核对或应用被拒绝的原因。一律表示状态未变，可封存为“未执行”。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reject {
    /// 作用域修订已变，对应 [`CommandError::Stale`]。
    Stale {
        /// 过期的作用域。
        scope: Scope,
        /// 请求预期的修订。
        expected: u64,
        /// 当前的修订。
        actual: u64,
    },
    /// 超出触达距离。
    OutOfReach,
    /// 视线被遮挡。
    NoLineOfSight,
    /// 工具种类或档位不够。
    WrongTool,
    /// 放不下。
    NoSpace {
        /// 放不下的物品。
        key: ResKey,
        /// 缺少的容量。
        short: u32,
    },
    /// 无权操作。
    Denied,
    /// 目标不存在。
    Missing,
    /// 读写集冲突，两个计划写同一作用域。
    Conflict,
    /// 请求或账本本身无效，原因为固定说明。
    Invalid(&'static str),
}

impl fmt::Display for Reject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stale {
                scope,
                expected,
                actual,
            } => write!(
                f,
                "{} 的修订已变：预期 {expected}，当前 {actual}",
                scope.domain
            ),
            Self::OutOfReach => f.write_str("超出触达距离"),
            Self::NoLineOfSight => f.write_str("视线被遮挡"),
            Self::WrongTool => f.write_str("工具不符"),
            Self::NoSpace { key, short } => write!(f, "{} 放不下，缺 {short}", key.item),
            Self::Denied => f.write_str("无权操作"),
            Self::Missing => f.write_str("目标不存在"),
            Self::Conflict => f.write_str("读写集冲突"),
            Self::Invalid(why) => write!(f, "无效：{why}"),
        }
    }
}

impl std::error::Error for Reject {}

/// `Stale` 映射为 [`CommandError::Stale`]；其余映射为 [`CommandError::Rejected`]，
/// 说明取自 `Display`。读写集 `Conflict` 不映射为 [`CommandError::Conflict`]，
/// 后者专指同一 `(player, op)` 的幂等冲突。
impl From<Reject> for CommandError {
    fn from(r: Reject) -> Self {
        match r {
            Reject::Stale {
                expected, actual, ..
            } => CommandError::Stale { expected, actual },
            other => CommandError::Rejected(other.to_string()),
        }
    }
}
