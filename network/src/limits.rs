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
    /// 关机信号之后继续收取请求的时间：信号到达前已发出、还在路上或尚未读到的请求照常处理。
    pub shutdown_linger: Duration,
    /// 优雅关机时给在途请求收尾的时间。
    pub shutdown_grace: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            handshaking: 64,
            connections: 1024,
            peer_connections: 28,
            peer_requests: 32,
            streams: 32,
            requests: 256,
            unauthenticated: 64,
            player_requests: 24,
            handshake: Duration::from_secs(8),
            first_request: Duration::from_secs(10),
            read: Duration::from_secs(3),
            handle: Duration::from_secs(8),
            app_idle: Duration::from_secs(90),
            transport_idle: Duration::from_secs(30),
            shutdown_linger: Duration::from_millis(200),
            shutdown_grace: Duration::from_secs(5),
        }
    }
}

/// 单项上限允许填到的最大值，挡住会让信号量或分配失败的数。
const MAX_SETTING: usize = 1_000_000;

impl Limits {
    /// 从命令行参数里取出所有 `--limit 名字=数值`，返回调整后的上限和剩下的参数。
    /// 名字与字段同名，只开放数量类字段，超时不开放。
    pub fn take_flags(args: &[String]) -> Result<(Self, Vec<String>), String> {
        let (mut limits, mut rest) = (Self::default(), Vec::new());
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg != "--limit" {
                rest.push(arg.clone());
                continue;
            }
            let spec = args.next().ok_or("--limit 后缺少 名字=数值")?;
            limits.set(spec)?;
        }
        Ok((limits, rest))
    }

    fn set(&mut self, spec: &str) -> Result<(), String> {
        let (name, value) = spec.split_once('=').ok_or("--limit 要写成 名字=数值")?;
        let n = value
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=MAX_SETTING).contains(n))
            .ok_or_else(|| format!("--limit {name} 的数值要在 1 到 {MAX_SETTING} 之间"))?;
        let slot = match name {
            "handshaking" => &mut self.handshaking,
            "connections" => &mut self.connections,
            "peer_connections" => &mut self.peer_connections,
            "peer_requests" => &mut self.peer_requests,
            "requests" => &mut self.requests,
            "unauthenticated" => &mut self.unauthenticated,
            "player_requests" => &mut self.player_requests,
            "streams" => {
                self.streams = n as u32;
                return Ok(());
            }
            _ => return Err(format!("未知的上限名字 {name}")),
        };
        *slot = n;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn limit_flags_are_taken_out_and_validated() {
        let line = args(&[
            "a",
            "--limit",
            "connections=5000",
            "b",
            "--limit",
            "streams=64",
        ]);
        let (l, rest) = Limits::take_flags(&line).unwrap();
        assert_eq!((l.connections, l.streams, l.requests), (5000, 64, 256));
        assert_eq!(rest, args(&["a", "b"]));
        for bad in [
            "connections=0",
            "connections=9999999",
            "nope=1",
            "connections",
        ] {
            assert!(
                Limits::take_flags(&args(&["--limit", bad])).is_err(),
                "{bad}"
            );
        }
        assert!(Limits::take_flags(&args(&["--limit"])).is_err());
    }
}
