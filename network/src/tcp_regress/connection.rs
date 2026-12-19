//! 连接复用与帧错误：取消、半帧、PING、部分回复。
use super::*;
use crate::{
    client::read_frame,
    frame::{self, PING, PONG, REQ, RESP},
    limits::Limits,
    snapshot,
    trust::Trust,
    Mode, Session,
};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::time::Instant;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancelled_request_never_leaks_its_receipt_to_the_next_one() {
    let f = start(Limits::default(), Duration::from_millis(800)).await;
    let session = Session::new(f.addr, f.trust.clone());
    let slow = snapshot::request(SLOW, None).unwrap();
    let cancelled = tokio::time::timeout(
        Duration::from_millis(200),
        session.request(Mode::Tcp, &slow),
    )
    .await;
    assert!(
        cancelled.is_err(),
        "the slow request must still be running: {:?}",
        cancelled.map(|r| r.map(|(t, _)| t))
    );
    let fast = snapshot::request(FAST, None).unwrap();
    let (_, mut reply) = session.request(Mode::Tcp, &fast).await.unwrap();
    let frame = read_frame(&mut reply).await.unwrap();
    snapshot::decode(&frame, FAST, None).expect("reply belongs to the second request");
    assert!(
        f.limiter.accepted_connections() >= 2,
        "the cancelled connection was discarded"
    );
}

#[tokio::test]
async fn half_frame_timeout_closes_the_connection() {
    let f = start(
        limits(|l| l.read = Duration::from_millis(300)),
        Duration::ZERO,
    )
    .await;
    let mut stream = raw(&f).await;
    let mut header = vec![REQ];
    header.extend_from_slice(&100u32.to_le_bytes());
    header.extend_from_slice(&[0; 10]);
    tokio::io::AsyncWriteExt::write_all(&mut stream, &header)
        .await
        .unwrap();
    assert_eq!(
        drain(&mut stream, Duration::from_secs(3)).await,
        0,
        "no reply, just close"
    );
}

#[tokio::test]
async fn ping_with_payload_closes_the_connection() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let mut stream = raw(&f).await;
    frame::write(&mut stream, PING, &[1, 2, 3]).await.unwrap();
    assert_eq!(drain(&mut stream, Duration::from_secs(3)).await, 0);
}

#[tokio::test]
async fn pings_do_not_refresh_the_application_idle_deadline() {
    let quiet = Duration::from_millis(600);
    let f = start(
        limits(|l| {
            l.first_request = quiet;
            l.app_idle = quiet;
        }),
        Duration::ZERO,
    )
    .await;
    let mut stream = raw(&f).await;
    let (start, mut pongs) = (Instant::now(), 0);
    loop {
        if frame::write(&mut stream, PING, &[]).await.is_err() {
            break;
        }
        match tokio::time::timeout(Duration::from_millis(400), frame::read_header(&mut stream))
            .await
        {
            Ok(Ok((PONG, 0))) => pongs += 1,
            _ => break,
        }
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "idle deadline was refreshed by PING"
        );
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    assert!(pongs >= 1 && start.elapsed() < Duration::from_millis(1500));
}

/// 假服务端：读到请求后按 `script` 回复，并数一数收到几次请求。
async fn fake_server(partial: bool) -> (SocketAddr, Trust, Arc<std::sync::atomic::AtomicUsize>) {
    let home = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(home.path()).unwrap();
    let acceptor =
        tokio_rustls::TlsAcceptor::from(Arc::new(id.server_config(crate::ALPN).unwrap()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (addr, seen) = (
        listener.local_addr().unwrap(),
        Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    );
    let counter = seen.clone();
    tokio::spawn(async move {
        let _home = home;
        while let Ok((socket, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let counter = counter.clone();
            tokio::spawn(async move {
                let Ok(mut stream) = acceptor.accept(socket).await else {
                    return;
                };
                if let Ok((kind, len)) = frame::read_header(&mut stream).await {
                    if kind != REQ || frame::read_payload(&mut stream, len).await.is_err() {
                        return;
                    }
                    counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if partial {
                        // 回复头声明 100 字节，只给 10 字节就断开。
                        let mut bytes = vec![RESP];
                        bytes.extend_from_slice(&100u32.to_le_bytes());
                        bytes.extend_from_slice(&[0; 10]);
                        let _ = tokio::io::AsyncWriteExt::write_all(&mut stream, &bytes).await;
                    }
                }
            });
        }
    });
    (addr, Trust::Pinned(id.fingerprint()), seen)
}

#[tokio::test]
async fn partial_reply_is_never_resent() {
    let (addr, trust, seen) = fake_server(true).await;
    let session = Session::new(addr, trust);
    assert!(session.probe(Mode::Tcp).await.is_err());
    assert_eq!(
        seen.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "no automatic resend"
    );
}

#[tokio::test]
async fn failure_before_any_reply_byte_is_retried_exactly_once() {
    let (addr, trust, seen) = fake_server(false).await;
    let session = Session::new(addr, trust);
    assert!(session.probe(Mode::Tcp).await.is_err());
    assert_eq!(
        seen.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "one transparent retry"
    );
}
