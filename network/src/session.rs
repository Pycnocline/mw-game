//! 调用方持有的连接会话：QUIC 下复用同一条连接，每个请求一条流。
use crate::{
    client::{connect, Channel},
    error::RequestError,
    limits::{CLIENT_IDLE, REQUEST_DEADLINE},
    session_tcp::{lane_of, Lanes},
    traffic::{Counted, Traffic},
    trust::Trust,
    Mode, Transport, REQUEST, RESPONSE,
};
use anyhow::{ensure, Context as _, Result};
use std::{
    net::SocketAddr,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Instant,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, ReadBuf},
    net::TcpStream,
    sync::Mutex,
    time::{sleep, timeout, timeout_at},
};
use tokio_rustls::client::TlsStream;

type TcpChannel = Box<TlsStream<TcpStream>>;

/// 一个服务端的连接会话。由调用方显式持有，没有进程级全局表；丢弃即关闭连接。
///
/// 首次请求时建连，之后复用，空闲 60 秒后自动回收。QUIC 每个请求一条流；TCP 持有两条
/// 持久连接（小请求与大回复各一条），每条同一时刻一个请求，闲置较久的连接先发 PING 确认存活。
/// `Trust::Inspect` 每次都重新握手。不同 `Mode` 的 QUIC 请求不共用连接。
pub struct Session {
    addr: SocketAddr,
    trust: Trust,
    live: Mutex<Option<Live>>,
    lanes: Lanes,
    traffic: Arc<Traffic>,
}

struct Live {
    mode: Mode,
    conn: quinn::Connection,
    used: Instant,
}

/// 已通过状态检查的回复体。
pub(crate) enum Reply {
    /// 持有连接句柄，保证回复读完之前连接不会被提前关闭。
    #[allow(dead_code)]
    Quic(quinn::Connection, quinn::RecvStream),
    /// TCP 的回复体已整帧读入内存（最大约 5 MiB）。
    Buf(std::io::Cursor<Vec<u8>>),
}

impl AsyncRead for Reply {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Reply::Quic(_, recv) => Pin::new(recv).poll_read(cx, buf),
            Reply::Buf(cursor) => Pin::new(cursor).poll_read(cx, buf),
        }
    }
}

/// 一次尝试失败的原因，决定是否重试。
pub(crate) enum Failure {
    /// 连接已坏且没有收到回复字节，可换连接重发。
    Stale(anyhow::Error),
    /// 建连被服务端拒绝（过载），可退避后重建。
    Refused(anyhow::Error),
    /// 已经收到部分回复后连接断了：服务端可能已经执行，不能重发。
    Partial(anyhow::Error),
    Final(anyhow::Error),
}

enum Chan {
    Quic(quinn::Connection),
    /// `fresh` 是刚建好、还没放进通道的连接。
    Tcp(usize, Option<TcpChannel>),
}

impl Session {
    /// 创建尚未连接的会话，首次请求时才建立连接。
    pub fn new(addr: SocketAddr, trust: Trust) -> Self {
        Self {
            addr,
            trust,
            live: Mutex::new(None),
            lanes: Lanes::default(),
            traffic: Arc::default(),
        }
    }

    /// 本会话的收发统计。
    pub fn traffic(&self) -> Arc<Traffic> {
        self.traffic.clone()
    }

    /// 探测服务端是否应答，返回实际使用的传输。
    pub async fn probe(&self, mode: Mode) -> Result<Transport> {
        let (transport, mut reply) = self.request(mode, REQUEST).await?;
        timeout(REQUEST_DEADLINE, async {
            let mut buf = [0u8; RESPONSE.len()];
            reply.read_exact(&mut buf).await?;
            ensure!(&buf == RESPONSE, "unexpected probe response");
            Ok(transport)
        })
        .await
        .context("probe timed out")?
    }

    /// 发出一个请求并读到状态字节。
    ///
    /// - 连接层失败且还没收到任何回复字节：只读请求在新连接上重发一次，写请求由上层先核账。
    /// - 建连时被服务端拒绝（连接数已满）：按 0.25、0.5、1、2 秒退避再建，仍被拒则返回 `Busy`。
    /// - 服务端回复“忙”或请求超时：不在这里重试，以带类型的错误交给调用方。
    pub(crate) async fn request(
        &self,
        mode: Mode,
        query: &[u8],
    ) -> Result<(Transport, Counted<Reply>)> {
        let since = Instant::now();
        let done = self.deliver(mode, query).await;
        self.traffic.asked(query, since, done.is_ok());
        done.map(|(t, reply)| (t, Counted::new(reply, query, self.traffic.clone())))
    }

    async fn deliver(&self, mode: Mode, query: &[u8]) -> Result<(Transport, Reply)> {
        // 重试与退避共用同一个总期限，不会各自再得一个 15 秒。
        let deadline = tokio::time::Instant::now() + REQUEST_DEADLINE;
        let mut retried = false;
        let mut backoff = std::time::Duration::from_millis(250);
        loop {
            match timeout_at(deadline, self.attempt(mode, query)).await {
                Ok(Ok(done)) => return Ok(done),
                Ok(Err(Failure::Stale(error))) => {
                    self.lanes.expire();
                    if retried || query.starts_with(crate::authority::CMD_REQUEST) {
                        return Err(error);
                    }
                    retried = true;
                    self.live.lock().await.take();
                    self.lanes.clear(lane_of(query)).await;
                }
                Ok(Err(Failure::Refused(_))) if backoff <= std::time::Duration::from_secs(2) => {
                    if timeout_at(deadline, sleep(backoff)).await.is_err() {
                        return Err(RequestError::Timeout.into());
                    }
                    backoff *= 2;
                }
                Ok(Err(
                    Failure::Refused(error) | Failure::Partial(error) | Failure::Final(error),
                )) => return Err(error),
                Err(_) => {
                    self.live.lock().await.take();
                    self.lanes.clear(lane_of(query)).await;
                    return Err(RequestError::Timeout.into());
                }
            }
        }
    }

    async fn attempt(
        &self,
        mode: Mode,
        query: &[u8],
    ) -> std::result::Result<(Transport, Reply), Failure> {
        let lane = lane_of(query);
        let reusable = !matches!(self.trust, Trust::Inspect);
        let chan =
            if mode == Mode::Tcp || (mode == Mode::Auto && self.lanes.has_conn(lane) && reusable) {
                Chan::Tcp(lane, None)
            } else {
                self.channel(mode, lane).await.map_err(|error| {
                    if RequestError::of(&error) == Some(RequestError::Busy) {
                        Failure::Refused(error)
                    } else {
                        Failure::Final(error)
                    }
                })?
            };
        match chan {
            Chan::Quic(conn) => {
                let exchange = async {
                    let (mut send, mut recv) = conn.open_bi().await?;
                    send.write_all(query).await?;
                    send.finish()?;
                    let mut status = [0u8; 1];
                    recv.read_exact(&mut status).await?;
                    Ok::<_, anyhow::Error>((status[0], recv))
                };
                match exchange.await {
                    Ok((RequestError::STATUS_OK, recv)) => {
                        Ok((Transport::Quic, Reply::Quic(conn, recv)))
                    }
                    Ok((code, _)) => Err(Failure::Final(RequestError::from_status(code).into())),
                    Err(error) => Err(Failure::Stale(error)),
                }
            }
            Chan::Tcp(lane, fresh) => {
                let dial = || self.dial_tcp();
                let body = self
                    .lanes
                    .exchange(lane, fresh, reusable, query, dial)
                    .await?;
                Ok((Transport::Tcp, Reply::Buf(std::io::Cursor::new(body))))
            }
        }
    }

    async fn dial_tcp(&self) -> Result<TcpChannel> {
        match connect(self.addr, Mode::Tcp, self.trust.clone()).await? {
            Channel::Tcp(stream) => Ok(stream),
            Channel::Quic(_) => anyhow::bail!("unexpected QUIC channel"),
        }
    }

    async fn channel(&self, mode: Mode, lane: usize) -> Result<Chan> {
        let reusable = !matches!(self.trust, Trust::Inspect);
        let mut live = self.live.lock().await;
        if let Some(l) = live.as_mut() {
            if reusable
                && l.mode == mode
                && l.conn.close_reason().is_none()
                && l.used.elapsed() < CLIENT_IDLE
            {
                l.used = Instant::now();
                return Ok(Chan::Quic(l.conn.clone()));
            }
            if let Some(old) = live.take() {
                old.conn.close(quinn::VarInt::from_u32(0), b"idle");
            }
        }
        match connect(self.addr, mode, self.trust.clone()).await? {
            Channel::Quic(conn) => {
                if reusable {
                    *live = Some(Live {
                        mode,
                        conn: conn.clone(),
                        used: Instant::now(),
                    });
                }
                Ok(Chan::Quic(conn))
            }
            Channel::Tcp(stream) => Ok(Chan::Tcp(lane, Some(stream))),
        }
    }
}
