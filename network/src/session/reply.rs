//! 一次请求的结局：可读的回复体，或带重试含义的失败。
use crate::chooser::Meter;
use std::{
    pin::Pin,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, ReadBuf};

/// 已通过状态检查的回复体。
pub(crate) enum Reply {
    /// 持有连接句柄，保证回复读完之前连接不会被提前关闭。
    #[allow(dead_code)]
    Quic(quinn::Connection, quinn::RecvStream, Option<Meter>),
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
            Reply::Quic(_, recv, meter) => {
                let before = buf.filled().len();
                let done = AsyncRead::poll_read(Pin::new(recv), cx, buf);
                if let Some(meter) = meter {
                    meter.read(buf.filled().len() - before);
                }
                done
            }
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
