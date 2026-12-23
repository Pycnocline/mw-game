//! QUIC 长连接：一条连接上每个请求一条双向流，请求读取与处理各自限时。
use crate::{
    error::RequestError,
    limiter::{ConnPermit, Handshake, Limiter},
    limits::MAX_REQUEST,
    serve::{intake_closed, is_parked, ticket_of, Handlers, Reply},
};
use quinn::{RecvStream, SendStream, VarInt};
use std::{net::IpAddr, sync::Arc, time::Duration};
use tokio::{
    sync::watch,
    task::JoinSet,
    time::{timeout, timeout_at, Instant},
};

/// 处理超时后写出状态字节的最短时间。
const STATUS_GRACE: Duration = Duration::from_secs(1);

pub(crate) async fn serve_conn(
    incoming: quinn::Incoming,
    handlers: Arc<Handlers>,
    limiter: Arc<Limiter>,
    handshake: Handshake,
    _permit: ConnPermit,
    mut stop: watch::Receiver<bool>,
) {
    let limits = limiter.limits().clone();
    let Ok(Ok(conn)) = timeout(limits.handshake, async { incoming.await }).await else {
        return;
    };
    drop(handshake);
    if crate::check_quic_protocol(&conn).is_err() {
        return;
    }
    let ip = conn.remote_address().ip();
    let mut streams = JoinSet::new();
    let mut wait = limits.first_request;
    let mut closed = std::pin::pin!(intake_closed(&mut stop, limits.shutdown_linger));
    loop {
        tokio::select! {
            accepted = timeout(wait, conn.accept_bi()) => match accepted {
                Ok(Ok((send, recv))) => {
                    wait = limits.app_idle;
                    streams.spawn(serve_stream(send, recv, ip, handlers.clone(), limiter.clone()));
                }
                Ok(Err(_)) => break,
                Err(_) => {
                    conn.close(VarInt::from_u32(0), b"idle");
                    break;
                }
            },
            Some(_) = streams.join_next(), if !streams.is_empty() => {}
            _ = &mut closed => {
                // 优雅关机：收取期结束后，在途请求在宽限期内收尾，再以关闭码 3 关闭。
                let drain = async { while streams.join_next().await.is_some() {} };
                let _ = timeout(limits.shutdown_grace, drain).await;
                conn.close(VarInt::from_u32(3), b"shutdown");
                break;
            }
        }
    }
}

async fn serve_stream(
    mut send: SendStream,
    mut recv: RecvStream,
    ip: IpAddr,
    handlers: Arc<Handlers>,
    limiter: Arc<Limiter>,
) {
    let limits = limiter.limits();
    let request = match timeout(limits.read, recv.read_to_end(MAX_REQUEST)).await {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(_)) => return status_only(send, RequestError::Rejected, limits.handle).await,
        Err(_) => return status_only(send, RequestError::Timeout, limits.handle).await,
    };
    let Some(_permit) = limiter.request(ip, ticket_of(&request), is_parked(&request)) else {
        return status_only(send, RequestError::Busy, limits.handle).await;
    };
    // 处理与写回复共用一个期限；名额（`_permit`）保持到本函数结束，
    // 即回复写完、对端确认收完或期限到。
    let deadline = Instant::now() + limits.handle;
    let mut cursor = request.as_slice();
    let outcome = match timeout_at(deadline, handlers.reply(&mut cursor)).await {
        Ok(Ok(body)) => Ok(body),
        Ok(Err(error)) => Err(RequestError::of(&error).unwrap_or(RequestError::Rejected)),
        Err(_) => Err(RequestError::Timeout),
    };
    // 处理超时后仍留出一小段时间写出只含状态的回复。
    let deadline = deadline.max(Instant::now() + STATUS_GRACE);
    let _ = timeout_at(deadline, write_reply(&mut send, &outcome)).await;
}

/// 在途名额之外的错误回复：只写状态字节，限时。
async fn status_only(mut send: SendStream, error: RequestError, limit: Duration) {
    let _ = timeout(limit, write_reply(&mut send, &Err(error))).await;
}

/// 先写状态字节，再写回复体。出错时只写状态，流正常结束，对端一定能读到。
async fn write_reply(
    send: &mut SendStream,
    outcome: &Result<Reply, RequestError>,
) -> anyhow::Result<()> {
    match outcome {
        Ok(body) => {
            if matches!(body, Reply::Bulk(_)) {
                send.set_priority(-1)?;
            }
            send.write_all(&[RequestError::STATUS_OK]).await?;
            send.write_all(body.as_slice()).await?;
        }
        Err(error) => send.write_all(&[error.status()]).await?,
    }
    send.finish()?;
    send.stopped().await?;
    Ok(())
}
