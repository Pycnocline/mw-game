//! 请求级的带类型错误。调用方用 `downcast_ref::<RequestError>()` 区分可重试的过载与业务拒绝。
use std::fmt;

/// 一次请求的失败类别。
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RequestError {
    /// 服务端忙（在途请求或队列已满），稍后重试同一请求是安全的。
    Busy,
    /// 请求在服务端或客户端期限内没有完成，可重试。
    Timeout,
    /// 服务端明确拒绝（授权失败、请求无效、冲突等），重试不会改变结果。
    Rejected,
    /// 双方没有共同的协议版本。
    Incompatible,
    /// 这个操作号的回执已被服务端淘汰（或下界已越过它）。服务端没有再次执行。
    /// 只读请求重新取最新状态后换新操作号；**命令请求不得自动换号重发**，
    /// 必须先重新取权威状态核对效果。
    ResyncRequired,
}

impl RequestError {
    pub(crate) const STATUS_OK: u8 = 0;

    /// 过载类错误，保留原请求并退避后重试即可。
    pub fn is_retryable(self) -> bool {
        matches!(self, Self::Busy | Self::Timeout)
    }

    pub(crate) fn status(self) -> u8 {
        match self {
            Self::Busy => 1,
            Self::Timeout => 2,
            Self::Rejected => 3,
            Self::Incompatible => 4,
            Self::ResyncRequired => 5,
        }
    }

    pub(crate) fn from_status(code: u8) -> Self {
        match code {
            1 => Self::Busy,
            2 => Self::Timeout,
            4 => Self::Incompatible,
            5 => Self::ResyncRequired,
            _ => Self::Rejected,
        }
    }

    /// 在 `anyhow` 错误链中找出请求级错误。
    pub fn of(error: &anyhow::Error) -> Option<Self> {
        error
            .chain()
            .find_map(|e| e.downcast_ref::<Self>().copied())
    }
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Busy => "server busy",
            Self::Timeout => "request timed out",
            Self::Rejected => "request rejected",
            Self::Incompatible => "protocol version incompatible, upgrade client or server",
            Self::ResyncRequired => "receipt expired, resynchronize before retrying",
        })
    }
}

impl std::error::Error for RequestError {}
