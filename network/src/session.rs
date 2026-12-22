//! 调用方持有的连接会话：QUIC 下复用同一条连接，每个请求一条流。
use crate::{
    chooser::{Chooser, Meter},
    client::{connect, Channel},
    error::RequestError,
    limits::{CLIENT_IDLE, REQUEST_DEADLINE},
    session_tcp::{is_bulk, lane_of, Lanes},
    traffic::{Counted, Traffic},
    trust::Trust,
    Mode, Transport, REQUEST, RESPONSE,
};
use anyhow::{ensure, Context as _, Result};
use std::{net::SocketAddr, sync::Arc, time::Instant};
use tokio::{
    io::AsyncReadExt,
    net::TcpStream,
    sync::Mutex,
    task::JoinSet,
    time::{sleep, timeout, timeout_at},
};
use tokio_rustls::client::TlsStream;

mod reply;
pub(crate) use reply::{Failure, Reply};

type TcpChannel = Box<TlsStream<TcpStream>>;

/// 一个服务端的连接会话。由调用方显式持有，没有进程级全局表；丢弃即关闭连接。
///
/// 首次请求时建连，之后复用，空闲 60 秒后自动回收。QUIC 每个请求一条流；TCP 持有两条
/// 持久连接（小请求与大回复各一条），每条同一时刻一个请求，闲置较久的连接先发 PING 确认存活。
/// `Trust::Inspect` 每次都重新握手。不同 `Mode` 的 QUIC 请求不共用连接。
pub struct Session {
    addr: SocketAddr,
    trust: Trust,
    live: Arc<Mutex<Option<Live>>>,
    lanes: Lanes,
    chooser: Chooser,
    /// 走着 TCP 时在后台再连 QUIC 的任务。会话丢弃时一起停掉。
    seeker: std::sync::Mutex<JoinSet<()>>,
    traffic: Arc<Traffic>,
}

struct Live {
    mode: Mode,
    conn: quinn::Connection,
    used: Instant,
}

impl Live {
    fn new(mode: Mode, conn: quinn::Connection) -> Self {
        Self {
            mode,
            conn,
            used: Instant::now(),
        }
    }

    fn usable(&self, mode: Mode) -> bool {
        self.mode == mode && self.conn.close_reason().is_none() && self.used.elapsed() < CLIENT_IDLE
    }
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
            live: Arc::default(),
            lanes: Lanes::default(),
            chooser: Chooser::default(),
            seeker: std::sync::Mutex::default(),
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
        let auto = mode == Mode::Auto && reusable;
        let bulk = auto && is_bulk(lane);
        let ready = if auto { self.ready_quic() } else { None };
        // 这个大回复交给 TCP，不论是试探还是已经换过去，都要把结果报给选路。
        let diverted = if bulk && ready.is_some() {
            self.chooser.divert()
        } else {
            None
        };
        let chan = match ready {
            _ if mode == Mode::Tcp || diverted.is_some() => Chan::Tcp(lane, None),
            Some(conn) => Chan::Quic(conn),
            None if auto && self.lanes.has_conn(lane) => {
                self.seek_quic();
                Chan::Tcp(lane, None)
            }
            None => self.channel(mode, lane).await.map_err(|error| {
                if RequestError::of(&error) == Some(RequestError::Busy) {
                    Failure::Refused(error)
                } else {
                    Failure::Final(error)
                }
            })?,
        };
        let since = Instant::now();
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
                        let meter = bulk.then(|| Meter::new(self.chooser.clone(), since));
                        Ok((Transport::Quic, Reply::Quic(conn, recv, meter)))
                    }
                    Ok((code, _)) => Err(Failure::Final(RequestError::from_status(code).into())),
                    Err(error) => Err(Failure::Stale(error)),
                }
            }
            Chan::Tcp(lane, fresh) => {
                let dial = || self.dial_tcp();
                let warm = self.lanes.has_conn(lane);
                let done = self
                    .lanes
                    .exchange(lane, fresh, reusable, query, dial)
                    .await;
                let body = done?;
                if let Some(diverted) = diverted {
                    diverted.done(body.len() as u64, since.elapsed(), warm);
                }
                Ok((Transport::Tcp, Reply::Buf(std::io::Cursor::new(body))))
            }
        }
    }

    /// 已经连着、可以直接用的 QUIC 连接。有别的请求正在建连时不等它。
    fn ready_quic(&self) -> Option<quinn::Connection> {
        let mut live = self.live.try_lock().ok()?;
        let l = live.as_mut()?;
        l.usable(Mode::Auto).then(|| {
            l.used = Instant::now();
            l.conn.clone()
        })
    }

    /// 正走着 TCP：到时候了就在后台再连一次 QUIC，连上后的请求会自己换过去。
    fn seek_quic(&self) {
        if !self.chooser.seek_quic(Instant::now()) {
            return;
        }
        let (live, addr, trust) = (self.live.clone(), self.addr, self.trust.clone());
        let mut seeker = self.seeker.lock().unwrap_or_else(|e| e.into_inner());
        while seeker.try_join_next().is_some() {}
        seeker.spawn(async move {
            let Ok(Channel::Quic(conn)) = connect(addr, Mode::Quic, trust).await else {
                return;
            };
            let mut live = live.lock().await;
            if live.as_ref().is_none_or(|l| !l.usable(Mode::Auto)) {
                *live = Some(Live::new(Mode::Auto, conn));
            }
        });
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
            if reusable && l.usable(mode) {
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
                    *live = Some(Live::new(mode, conn.clone()));
                }
                Ok(Chan::Quic(conn))
            }
            Channel::Tcp(stream) => Ok(Chan::Tcp(lane, Some(stream))),
        }
    }
}
