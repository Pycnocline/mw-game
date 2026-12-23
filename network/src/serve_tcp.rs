//! TCP 长连接：一条 TLS 连接上顺序处理多个请求。
//!
//! 连接关闭规则（任何一条成立就直接关闭，绝不继续解析后续字节）：
//! 请求载荷读取超时或出错、PING 带载荷、回复写出超时或出错、未知帧。
use crate::{
    error::RequestError,
    frame::{self, CLOSE, CLOSE_NORMAL, CLOSE_OVERLOAD, CLOSE_SHUTDOWN, PING, PONG, REQ},
    limiter::{ConnPermit, Limiter},
    limits::MAX_REQUEST,
    serve::{intake_closed, is_parked, ticket_of, Handlers},
    ALPN,
};
use std::{net::IpAddr, sync::Arc, time::Duration};
use tokio::{
    io::AsyncWrite,
    net::TcpStream,
    sync::watch,
    time::{timeout, timeout_at, Instant},
};
use tokio_rustls::TlsAcceptor;

/// 处理超时后写出只含状态的回复的最短时间。
const STATUS_GRACE: Duration = Duration::from_secs(1);

pub(crate) async fn serve_tcp(
    acceptor: TlsAcceptor,
    socket: TcpStream,
    ip: IpAddr,
    handlers: Arc<Handlers>,
    limiter: Arc<Limiter>,
    mut stop: watch::Receiver<bool>,
    _permit: ConnPermit,
) {
    let limits = limiter.limits().clone();
    let Ok(Ok(mut stream)) = timeout(limits.handshake, acceptor.accept(socket)).await else {
        return;
    };
    if stream.get_ref().1.alpn_protocol() != Some(ALPN) {
        return;
    }
    // 应用层空闲期限只在完成一个请求后顺延，PING 不刷新它。
    let mut idle_until = Instant::now() + limits.first_request;
    // 跨请求保留同一个收尾计时，连续发请求的对端不能把它往后推。
    let mut closed = std::pin::pin!(intake_closed(&mut stop, limits.shutdown_linger));
    loop {
        // 两次请求之间才响应关机；正在处理的请求由 `Server::run` 的宽限期兜底。
        let header = tokio::select! {
            header = timeout_at(idle_until, frame::read_header(&mut stream)) => header,
            _ = &mut closed => {
                let _ = frame::write(&mut stream, CLOSE, &[CLOSE_SHUTDOWN]).await;
                return;
            }
        };
        let Ok(Ok((kind, len))) = header else { return };
        match kind {
            PING if len == 0 => {
                if frame::write(&mut stream, PONG, &[]).await.is_err() {
                    return;
                }
            }
            REQ if len <= MAX_REQUEST => {
                let read = timeout(limits.read, frame::read_payload(&mut stream, len)).await;
                let Ok(Ok(request)) = read else { return };
                if !answer(&mut stream, &request, ip, &handlers, &limiter).await {
                    return;
                }
                idle_until = Instant::now() + limits.app_idle;
            }
            // 过大的请求：回过载关闭帧。
            REQ => {
                let _ = frame::write(&mut stream, CLOSE, &[CLOSE_OVERLOAD]).await;
                return;
            }
            CLOSE => {
                let _ = frame::write(&mut stream, CLOSE, &[CLOSE_NORMAL]).await;
                return;
            }
            // 带载荷的 PING、对端的其他帧和未知帧都结束连接。
            _ => return,
        }
    }
}

/// 处理一个请求并写出回复，返回连接是否还能继续使用。
///
/// 在途名额持有到回复写完或失败；处理与写回复共用 `handle` 期限，
/// 与 QUIC 一致，所以慢读的对端不会让在途内存无限增长。
pub(crate) async fn answer(
    stream: &mut (impl AsyncWrite + Unpin),
    request: &[u8],
    ip: IpAddr,
    handlers: &Handlers,
    limiter: &Arc<Limiter>,
) -> bool {
    let limits = limiter.limits();
    let permit = limiter.request(ip, ticket_of(request), is_parked(request));
    let deadline = Instant::now() + limits.handle;
    let outcome = match &permit {
        None => Err(RequestError::Busy),
        Some(_) => {
            let mut cursor = request;
            match timeout_at(deadline, handlers.reply(&mut cursor)).await {
                Ok(Ok(body)) => Ok(body),
                Ok(Err(error)) => Err(RequestError::of(&error).unwrap_or(RequestError::Rejected)),
                Err(_) => Err(RequestError::Timeout),
            }
        }
    };
    let (status, body) = match &outcome {
        Ok(body) => (RequestError::STATUS_OK, body.as_slice()),
        Err(error) => (error.status(), &[][..]),
    };
    let deadline = deadline.max(Instant::now() + STATUS_GRACE);
    let sent = timeout_at(deadline, frame::write_reply(stream, status, body)).await;
    drop(outcome);
    drop(permit);
    matches!(sent, Ok(Ok(())))
}
