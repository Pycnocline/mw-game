//! QUIC 长连接：一条连接上每个请求一条双向流，请求读取与处理各自限时。
use crate::{
    error::RequestError,
    limiter::{ConnPermit, Handshake, Limiter},
    limits::MAX_REQUEST,
    serve::{ticket_of, Handlers},
};
use quinn::{RecvStream, SendStream, VarInt};
use std::{net::IpAddr, sync::Arc, time::Duration};
use tokio::{task::JoinSet, time::timeout};

pub(crate) async fn serve_conn(
    incoming: quinn::Incoming,
    handlers: Arc<Handlers>,
    limiter: Arc<Limiter>,
    handshake: Handshake,
    _permit: ConnPermit,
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
        }
    }
}

async fn serve_stream(
    send: SendStream,
    mut recv: RecvStream,
    ip: IpAddr,
    handlers: Arc<Handlers>,
    limiter: Arc<Limiter>,
) {
    let limits = limiter.limits();
    let request = match timeout(limits.read, recv.read_to_end(MAX_REQUEST)).await {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(_)) => return finish(send, Err(RequestError::Rejected), limits.handle).await,
        Err(_) => return finish(send, Err(RequestError::Timeout), limits.handle).await,
    };
    // 许可保持到回复写完，在途计数包含慢读的对端。
    let Some(_permit) = limiter.request(ip, ticket_of(&request)) else {
        return finish(send, Err(RequestError::Busy), limits.handle).await;
    };
    let mut cursor = request.as_slice();
    let outcome = match timeout(limits.handle, handlers.reply(&mut cursor)).await {
        Ok(Ok(body)) => Ok(body),
        Ok(Err(error)) => Err(RequestError::of(&error).unwrap_or(RequestError::Rejected)),
        Err(_) => Err(RequestError::Timeout),
    };
    finish(send, outcome, limits.handle).await;
}

/// 先写状态字节，再写回复体。出错时只写状态，流正常结束，对端一定能读到。
async fn finish(mut send: SendStream, outcome: Result<Vec<u8>, RequestError>, limit: Duration) {
    let _ = timeout(limit, async {
        match &outcome {
            Ok(body) => {
                send.write_all(&[RequestError::STATUS_OK]).await?;
                send.write_all(body).await?;
            }
            Err(error) => send.write_all(&[error.status()]).await?,
        }
        send.finish()?;
        send.stopped().await?;
        Ok::<_, anyhow::Error>(())
    })
    .await;
}
