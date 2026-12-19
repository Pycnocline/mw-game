//! 服务端并发上限与各类超时。默认值见 `docs/design/foundation/quic-session.md`。
use std::time::Duration;

/// 连接、请求与计时的可配置上限。
#[derive(Clone, Debug)]
pub struct Limits {
    /// 同时处于握手中的连接数。
    pub handshaking: usize,
    /// 已建立连接总数（TCP 另按文件描述符上限钳制）。
    pub connections: usize,
    /// 单个远端（IPv6 按 /64）的连接数。
    pub peer_connections: usize,
    /// 单个远端的在途请求数。
    pub peer_requests: usize,
    /// 每个连接的并发流数。
    pub streams: u32,
    /// 全服在途请求数。
    pub requests: usize,
    /// 不带票据的请求共用的在途池。
    pub unauthenticated: usize,
    /// 每个票据（玩家）的在途请求数。
    pub player_requests: usize,
    /// 握手期限。
    pub handshake: Duration,
    /// 握手完成到首个请求的期限。
    pub first_request: Duration,
    /// 读完整个请求的期限。
    pub read: Duration,
    /// 处理并写完回复的期限。
    pub handle: Duration,
    /// 连接上没有任何应用请求的最长时间。
    pub app_idle: Duration,
    /// 传输层空闲超时。
    pub transport_idle: Duration,
    /// 优雅关机时给在途请求收尾的时间。
    pub shutdown_grace: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            handshaking: 64,
            connections: 1024,
            peer_connections: 16,
            peer_requests: 16,
            streams: 16,
            requests: 256,
            unauthenticated: 64,
            player_requests: 8,
            handshake: Duration::from_secs(8),
            first_request: Duration::from_secs(10),
            read: Duration::from_secs(3),
            handle: Duration::from_secs(8),
            app_idle: Duration::from_secs(90),
            transport_idle: Duration::from_secs(30),
            shutdown_grace: Duration::from_secs(5),
        }
    }
}

/// 客户端：单个请求从发出到读完回复的期限。
pub(crate) const REQUEST_DEADLINE: Duration = Duration::from_secs(15);
/// 客户端：持有连接期间的传输层保活间隔（QUIC）；TCP 连接闲置超过它时先发 PING 确认存活。
pub(crate) const KEEP_ALIVE: Duration = Duration::from_secs(10);
/// 客户端：无请求多久后主动回收连接。
pub(crate) const CLIENT_IDLE: Duration = Duration::from_secs(60);
/// 最大请求字节数（最大的命令请求约 4.2 KiB）。
pub(crate) const MAX_REQUEST: usize = 8 * 1024;
/// TCP 回复帧的最大载荷（场景回复约 4 MiB 加余量）。
pub(crate) const MAX_RESPONSE: usize = 5 << 20;
/// TCP 连接闲置后发 PING 等待 PONG 的期限。
pub(crate) const PONG_WAIT: Duration = Duration::from_secs(3);

/// 按文件描述符上限钳制连接数。读不到上限（非 Linux）时原样返回。
pub(crate) fn clamp_to_fd_limit(want: usize) -> usize {
    let soft = std::fs::read_to_string("/proc/self/limits")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|l| l.starts_with("Max open files"))
                .and_then(|l| l.split_whitespace().nth(3).map(str::to_owned))
        })
        .and_then(|v| v.parse::<usize>().ok());
    soft.map_or(want, |n| want.min(n.saturating_sub(128).max(16)))
}
