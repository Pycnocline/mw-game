//! `Session` 的 TCP 通道：几条持久 TLS 连接。每条连接同一时刻只有一个请求在途，后来的请求
//! 排队，跨国线路上每个要等一个往返。所以移动上报、挖放命令、延迟探测、变化通知各占一条，不排在
//! 周期查询后面；大回复（区块、演员）另走一条。
use crate::{
    error::RequestError,
    frame::{self, CLOSE, CLOSE_OVERLOAD, PING, PONG, REQ, RESP},
    limits::{CLIENT_IDLE, KEEP_ALIVE, MAX_RESPONSE, PONG_WAIT},
    session::Failure,
    REQUEST,
};
use anyhow::{anyhow, Result};
use std::{
    future::Future,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Instant,
};
use tokio::{io::AsyncReadExt, net::TcpStream, sync::Mutex, time::timeout};
use tokio_rustls::client::TlsStream;

type Stream = Box<TlsStream<TcpStream>>;

struct Conn {
    stream: Stream,
    used: Instant,
    /// 建连时的 [`Lanes::epoch`]。
    born: u64,
}

/// 周期查询等小请求。
const POLLS: usize = 0;
/// 大回复。
const BULK: usize = 1;
/// 移动上报。
const MOVES: usize = 2;
/// 挖放等命令。
const EDITS: usize = 3;
/// 延迟探测：单独走，量到的是线路往返，不含排队。
const PROBE: usize = 4;
/// 变化通知：服务端会扣住它，不能占着别的通道。
const NEWS: usize = 5;
/// 驾驶按键：开车时才建。
const HELM: usize = 6;
const LANES: usize = 7;

/// 请求走哪条通道。
pub(crate) fn lane_of(query: &[u8]) -> usize {
    if query.starts_with(crate::authority::PRESENCE_REQUEST) {
        return MOVES;
    }
    if query.starts_with(crate::authority::HELM_REQUEST) {
        return HELM;
    }
    if query.starts_with(crate::authority::CMD_REQUEST) {
        return EDITS;
    }
    if query.starts_with(crate::authority::news::NEWS_REQUEST) {
        return NEWS;
    }
    if query.starts_with(REQUEST) {
        return PROBE;
    }
    let small = query.starts_with(crate::authority::INTEREST_REQUEST)
        || query.starts_with(crate::authority::SPAWN_REQUEST)
        || query.starts_with(crate::authority::QUERY_REQUEST)
        || query.starts_with(crate::authority::CHAT_SEND_REQUEST)
        || query.starts_with(crate::authority::CHAT_POLL_REQUEST)
        || query.starts_with(crate::authority::SERVER_CMD_REQUEST)
        || query.starts_with(crate::authority::INV_REQUEST)
        || query.starts_with(crate::authority::CHEST_REQUEST)
        || query.starts_with(crate::authority::FACTORY_REQUEST)
        || query.starts_with(crate::authority::VAULT_REQUEST)
        || query.starts_with(crate::authority::CARGO_REQUEST)
        || query.starts_with(crate::authority::DECKS_REQUEST)
        || query.starts_with(crate::authority::VEHICLE_REQUEST)
        || query.starts_with(crate::authority::MOTION_REQUEST)
        || query.starts_with(crate::authority::DEATH_REQUEST)
        || query.starts_with(crate::authority::ROSTER_REQUEST);
    if small {
        POLLS
    } else {
        BULK
    }
}

/// 这条通道走的是大回复。
pub(crate) fn is_bulk(lane: usize) -> bool {
    lane == BULK
}

#[derive(Default)]
pub(crate) struct Lanes {
    conns: [Mutex<Option<Conn>>; LANES],
    /// 通道里大概率有一条可用连接。不加锁读取，免得被在途的大回复挡住。
    hint: [AtomicBool; LANES],
    /// 任何一条连接失效就加一，之前建的连接全部作废。
    epoch: AtomicU64,
}

impl Lanes {
    pub(crate) fn has_conn(&self, lane: usize) -> bool {
        self.hint[lane].load(Ordering::Relaxed)
    }

    /// 一条连接死了多半是服务端重启或网络换了，别的连接不能再用：命令发进死连接不会重发。
    /// 只记一笔，不等在途请求。
    pub(crate) fn expire(&self) {
        self.epoch.fetch_add(1, Ordering::Relaxed);
        for hint in &self.hint {
            hint.store(false, Ordering::Relaxed);
        }
    }

    pub(crate) async fn clear(&self, lane: usize) {
        self.conns[lane].lock().await.take();
        self.hint[lane].store(false, Ordering::Relaxed);
    }

    /// 在通道上发一个请求，返回回复体（状态字节已检查）。通道空着或连接已过期时，
    /// 用 `fresh`（刚建好的连接）或 `dial` 建一条；建连在持有通道锁时进行，所以每条通道同一时刻只建一次。
    /// `keep` 为假时用完即关（`Trust::Inspect`）。
    pub(crate) async fn exchange<F, Fut>(
        &self,
        lane: usize,
        fresh: Option<Stream>,
        keep: bool,
        query: &[u8],
        dial: F,
    ) -> Result<Vec<u8>, Failure>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Stream>>,
    {
        let mut guard = self.conns[lane].lock().await;
        // 连接在请求期间由当前请求独占：先从通道里取出来，完整收发成功才放回去。
        // 请求中途被取消（超时、调用方丢弃）时，连接随局部变量一起丢弃，里面残留的
        // 回复不会被下一个请求读到。
        let born = self.epoch.load(Ordering::Relaxed);
        let mut conn = match guard.take() {
            Some(conn) if conn.born == born && conn.used.elapsed() < CLIENT_IDLE => conn,
            _ => {
                let stream = match fresh {
                    Some(stream) => stream,
                    None => dial().await.map_err(|error| {
                        if RequestError::of(&error) == Some(RequestError::Busy) {
                            Failure::Refused(error)
                        } else {
                            Failure::Final(error)
                        }
                    })?,
                };
                Conn {
                    stream,
                    used: Instant::now(),
                    born,
                }
            }
        };
        self.hint[lane].store(false, Ordering::Relaxed);
        let result = roundtrip(&mut conn, query).await;
        // 带状态码的拒绝说明连接本身完好；其余失败（含半个回复）都丢弃连接。
        if keep && matches!(result, Ok(_) | Err(Failure::Final(_))) {
            conn.used = Instant::now();
            *guard = Some(conn);
            self.hint[lane].store(true, Ordering::Relaxed);
        }
        result
    }
}

async fn roundtrip(conn: &mut Conn, query: &[u8]) -> Result<Vec<u8>, Failure> {
    let stale = |error: anyhow::Error| Failure::Stale(error);
    if conn.used.elapsed() >= KEEP_ALIVE {
        // 闲置较久的连接先确认还活着，免得请求发进死连接后才发现。
        frame::write(&mut conn.stream, PING, &[])
            .await
            .map_err(|e| stale(e.into()))?;
        let pong = timeout(PONG_WAIT, frame::read_header(&mut conn.stream))
            .await
            .map_err(|_| stale(anyhow!("tcp keepalive timed out")))?
            .map_err(stale)?;
        if pong != (PONG, 0) {
            return Err(stale(anyhow!("unexpected keepalive reply")));
        }
    }
    frame::write(&mut conn.stream, REQ, query)
        .await
        .map_err(|e| stale(e.into()))?;
    // 没有收到任何回复字节的连接故障可以换连接重发；收到第一个字节之后的任何故障
    // 都不能重发（服务端可能已经执行），只能报错。
    let kind = conn.stream.read_u8().await.map_err(|e| stale(e.into()))?;
    let partial = |error: anyhow::Error| Failure::Partial(error.context("reply truncated"));
    let (kind, len) = frame::read_header_rest(kind, &mut conn.stream)
        .await
        .map_err(partial)?;
    let payload = frame::read_payload(&mut conn.stream, len)
        .await
        .map_err(partial)?;
    match (kind, payload.split_first()) {
        (RESP, Some((&RequestError::STATUS_OK, body))) => Ok(body.to_vec()),
        (RESP, Some((&code, _))) => Err(Failure::Final(RequestError::from_status(code).into())),
        // 服务端过载关闭：请求没有被处理，可以退避后重建。
        (CLOSE, Some((&CLOSE_OVERLOAD, _))) => Err(Failure::Refused(RequestError::Busy.into())),
        // 其他关闭（含关机）：请求没有被处理，换连接重发一次。
        (CLOSE, _) => Err(stale(anyhow!("connection closed by server"))),
        _ => Err(partial(anyhow!("malformed reply frame"))),
    }
}

const _: () = assert!(MAX_RESPONSE >= 4 << 20);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_edits_and_probes_never_queue_behind_polls_or_bulk() {
        let lanes = [
            lane_of(crate::authority::ROSTER_REQUEST),
            lane_of(crate::sync::batch::BATCH_REQUEST),
            lane_of(crate::authority::PRESENCE_REQUEST),
            lane_of(crate::authority::CMD_REQUEST),
            lane_of(REQUEST),
            lane_of(crate::authority::news::NEWS_REQUEST),
            lane_of(crate::authority::HELM_REQUEST),
        ];
        assert_eq!(lanes, [POLLS, BULK, MOVES, EDITS, PROBE, NEWS, HELM]);
    }

    #[test]
    fn four_players_behind_one_address_fit_the_peer_limit() {
        let most = crate::limits::Limits::default().peer_connections;
        assert!(most >= 4 * LANES, "每人 {LANES} 条，上限 {most}");
    }
}
