//! 调用方持有的连接会话：QUIC 下复用同一条连接，每个请求一条流。
use crate::{
    client::{connect, Channel},
    error::RequestError,
    limits::{CLIENT_IDLE, REQUEST_DEADLINE},
    trust::Trust,
    Mode, Transport, REQUEST, RESPONSE,
};
use anyhow::{ensure, Context as _, Result};
use std::{
    net::SocketAddr,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt, ReadBuf},
    net::TcpStream,
    sync::Mutex,
    time::{sleep, timeout},
};
use tokio_rustls::client::TlsStream;

/// 一个服务端的连接会话。由调用方显式持有，没有进程级全局表；丢弃即关闭连接。
///
/// QUIC 下首次请求时建连，之后复用，空闲 60 秒后自动回收。`Trust::Inspect` 与
/// TCP（`mw/1`，一条连接一个请求）每次都重新握手。不同 `Mode` 的请求不共用连接。
pub struct Session {
    addr: SocketAddr,
    trust: Trust,
    live: Mutex<Option<Live>>,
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
    Tcp(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Reply {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Reply::Quic(_, recv) => Pin::new(recv).poll_read(cx, buf),
            Reply::Tcp(stream) => Pin::new(stream.as_mut()).poll_read(cx, buf),
        }
    }
}

/// 一次尝试失败的原因，决定是否重试。
enum Failure {
    /// 连接已坏且没有收到回复字节，可换连接重发。
    Stale(anyhow::Error),
    /// 建连被服务端拒绝（过载），可退避后重建。
    Refused(anyhow::Error),
    Final(anyhow::Error),
}

enum Chan {
    Quic(quinn::Connection),
    Tcp(Box<TlsStream<TcpStream>>),
}

impl Session {
    /// 创建尚未连接的会话，首次请求时才建立连接。
    pub fn new(addr: SocketAddr, trust: Trust) -> Self {
        Self {
            addr,
            trust,
            live: Mutex::new(None),
        }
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
    /// - 连接层失败且还没收到任何回复字节：在新连接上重发一次同一请求（请求都按操作号幂等）。
    /// - 建连时被服务端拒绝（连接数已满）：按 0.25、0.5、1、2 秒退避再建，仍被拒则返回 `Busy`。
    /// - 服务端回复“忙”或请求超时：不在这里重试，以带类型的错误交给调用方。
    pub(crate) async fn request(&self, mode: Mode, query: &[u8]) -> Result<(Transport, Reply)> {
        let mut retried = false;
        let mut backoff = std::time::Duration::from_millis(250);
        loop {
            match timeout(REQUEST_DEADLINE, self.attempt(mode, query)).await {
                Ok(Ok(done)) => return Ok(done),
                Ok(Err(Failure::Stale(_))) if !retried => {
                    retried = true;
                    self.live.lock().await.take();
                }
                Ok(Err(Failure::Refused(_))) if backoff <= std::time::Duration::from_secs(2) => {
                    sleep(backoff).await;
                    backoff *= 2;
                }
                Ok(Err(
                    Failure::Stale(error) | Failure::Refused(error) | Failure::Final(error),
                )) => return Err(error),
                Err(_) => {
                    self.live.lock().await.take();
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
        let chan = self.channel(mode).await.map_err(|error| {
            if RequestError::of(&error) == Some(RequestError::Busy) {
                Failure::Refused(error)
            } else {
                Failure::Final(error)
            }
        })?;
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
            Chan::Tcp(mut stream) => {
                let sent = async {
                    stream.write_all(query).await?;
                    stream.flush().await
                };
                sent.await.map_err(|e| Failure::Final(e.into()))?;
                Ok((Transport::Tcp, Reply::Tcp(stream)))
            }
        }
    }

    async fn channel(&self, mode: Mode) -> Result<Chan> {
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
            Channel::Tcp(stream) => Ok(Chan::Tcp(stream)),
        }
    }
}
