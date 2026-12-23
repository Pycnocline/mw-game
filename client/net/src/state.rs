//! 客户端联机会话连接状态与在线玩家摘要类型。

use mw_network::Transport;
use mw_session::PlayerId;

/// 联机会话连接状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionState {
    /// 正在执行首次加密握手。
    Connecting,
    /// 已建立可用连接。
    Connected {
        /// 当前选中的加密传输协议。
        transport: Transport,
        /// 最近一次探测的往返耗时（毫秒）。
        rtt_ms: u32,
    },
    /// 连接中断，正在按指数退避自动重连。
    Reconnecting {
        /// 当前已失败的重连尝试次数。
        attempt: u32,
        /// 下次重连前等待的退避时间（毫秒）。
        backoff_ms: u64,
        /// 最近一次连接失败原因。
        last_error: String,
    },
    /// 会话已断开（如用户主动断开）。
    Disconnected {
        /// 断开原因描述。
        reason: String,
    },
}

/// 在线玩家摘要信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerInfo {
    /// 权威玩家编号。
    pub id: PlayerId,
}
