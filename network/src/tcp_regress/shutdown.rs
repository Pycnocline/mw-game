//! 关机与在途名额：慢读、立即关机、在途关机、关闭码。
use super::*;
use crate::{
    client::{connect, Channel},
    frame::{self, CLOSE},
    limits::Limits,
    serve::Handlers,
    serve_tcp::answer,
    snapshot, Mode, Server, Session,
};
use std::{sync::Arc, time::Duration};
use tokio::{io::AsyncWriteExt, time::Instant};

#[tokio::test]
async fn in_flight_slot_is_held_until_the_slow_reader_gives_up() {
    let l = Arc::new(limits(|l| l.handle = Duration::from_millis(600)));
    let limiter = crate::Limiter::new((*l).clone());
    let handlers = Arc::new(Handlers {
        snapshots: Some(Arc::new(source(Duration::ZERO))),
        ..Handlers::default()
    });
    let request = snapshot::request(BIG, None).unwrap();
    // 对端不读：缓冲只有 1 KiB，1 MiB 的回复写不完。
    let (mut server_side, _client_side) = tokio::io::duplex(1024);
    let task = {
        let (limiter, handlers) = (limiter.clone(), handlers.clone());
        tokio::spawn(async move {
            answer(
                &mut server_side,
                &request,
                "127.0.0.1".parse().unwrap(),
                &handlers,
                &limiter,
            )
            .await
        })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        limiter.requests_in_flight(),
        1,
        "slot still held while the reply is unsent"
    );
    assert!(!task.await.unwrap(), "write deadline closes the connection");
    assert_eq!(limiter.requests_in_flight(), 0);
}

#[tokio::test]
async fn shutdown_triggered_before_run_is_not_missed() {
    let home = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(home.path()).unwrap();
    let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
        .await
        .unwrap();
    server.shutdown_handle().trigger();
    let run = tokio::spawn(server.run());
    tokio::time::timeout(Duration::from_secs(3), run)
        .await
        .expect("run returns")
        .unwrap()
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn slow_request_cannot_hold_shutdown_past_the_grace_period() {
    let l = limits(|l| l.shutdown_grace = Duration::from_millis(300));
    let f = start(l, Duration::from_secs(4)).await;
    let session = Session::new(f.addr, f.trust.clone());
    let slow = snapshot::request(SLOW, None).unwrap();
    let pending = tokio::spawn(async move { session.request(Mode::Tcp, &slow).await.map(|_| ()) });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let began = Instant::now();
    f.stop.trigger();
    tokio::time::timeout(Duration::from_secs(3), f.run)
        .await
        .expect("run returns")
        .unwrap()
        .unwrap();
    assert!(began.elapsed() < Duration::from_millis(2500));
    pending.abort();
}

#[tokio::test]
async fn idle_connections_get_close_code_three_on_both_transports() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let mut tcp = raw(&f).await;
    let Channel::Quic(quic) = connect(f.addr, Mode::Quic, f.trust.clone()).await.unwrap() else {
        unreachable!()
    };
    tokio::time::sleep(Duration::from_millis(200)).await;
    f.stop.trigger();
    let (kind, len) = frame::read_header(&mut tcp).await.unwrap();
    let payload = frame::read_payload(&mut tcp, len).await.unwrap();
    assert_eq!((kind, payload), (CLOSE, vec![frame::CLOSE_SHUTDOWN]));
    match tokio::time::timeout(Duration::from_secs(3), quic.closed())
        .await
        .unwrap()
    {
        quinn::ConnectionError::ApplicationClosed(close) => {
            assert_eq!(u64::from(close.error_code), 3)
        }
        other => panic!("unexpected close: {other:?}"),
    }
    tokio::time::timeout(Duration::from_secs(3), f.run)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}

/// 客户端看不到服务端何时收到关机信号：紧挨着信号发出的请求仍要拿到回复，之后才收到关闭码 3。
#[tokio::test]
async fn requests_arriving_just_after_the_trigger_are_still_answered() {
    let l = limits(|l| l.shutdown_linger = Duration::from_secs(1));
    let f = start(l, Duration::ZERO).await;
    let mut tcp = raw(&f).await;
    let Channel::Quic(quic) = connect(f.addr, Mode::Quic, f.trust.clone()).await.unwrap() else {
        unreachable!()
    };
    tokio::time::sleep(Duration::from_millis(200)).await;
    f.stop.trigger();
    // 让服务端的连接任务先看到信号，再发请求。
    tokio::time::sleep(Duration::from_millis(100)).await;
    let request = snapshot::request(FAST, None).unwrap();
    frame::write(&mut tcp, frame::REQ, &request).await.unwrap();
    let (mut send, mut recv) = quic.open_bi().await.unwrap();
    send.write_all(&request).await.unwrap();
    send.shutdown().await.unwrap();

    let (kind, len) = frame::read_header(&mut tcp).await.unwrap();
    let reply = frame::read_payload(&mut tcp, len).await.unwrap();
    assert_eq!((kind, reply[0]), (frame::RESP, 0));
    let quic_reply = recv.read_to_end(1 << 10).await.unwrap();
    assert_eq!(quic_reply, reply);

    let (kind, len) = frame::read_header(&mut tcp).await.unwrap();
    let payload = frame::read_payload(&mut tcp, len).await.unwrap();
    assert_eq!((kind, payload), (CLOSE, vec![frame::CLOSE_SHUTDOWN]));
    tokio::time::timeout(Duration::from_secs(3), f.run)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}
