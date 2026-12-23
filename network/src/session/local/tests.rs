//! 进程内会话与网络会话给出同样的结果：探测、归类后的错误、按请求统计。
use super::*;
use crate::{Mode, Session, Transport};

#[tokio::test]
async fn probe_answers_without_a_socket() {
    let session = Session::local(Arc::default());
    assert!(session.is_local());
    for mode in [Mode::Auto, Mode::Quic, Mode::Tcp] {
        assert_eq!(session.probe(mode).await.unwrap(), Transport::Local);
    }
    let counted = session.traffic().take();
    assert_eq!(
        counted.get("probe").map(|t| (t.requests, t.failed)),
        Some((3, 0))
    );
}

#[tokio::test]
async fn errors_carry_the_status_a_remote_client_would_see() {
    let session = Session::local(Arc::default());
    // 没有权威服务时，生物环境请求答“版本不符”，区块同步只答“拒绝”。
    let cases = [
        (
            crate::authority::WILDLIFE_REQUEST,
            RequestError::Incompatible,
        ),
        (crate::sync::REQUEST, RequestError::Rejected),
    ];
    for (tag, want) in cases {
        let Err(error) = session.request(Mode::Auto, tag).await else {
            panic!("{tag:?} 不该成功");
        };
        assert_eq!(RequestError::of(&error), Some(want));
    }
    // 截断的请求也只是这一次失败，会话照常可用。
    assert!(session.request(Mode::Auto, b"PI").await.is_err());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Local);
}
