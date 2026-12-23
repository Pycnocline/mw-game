//! 客户端会话的收发统计：每类消息发了多少、收了多少、等了多久。只在本进程里数，不上报。
use std::{
    collections::BTreeMap,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::io::{AsyncRead, ReadBuf};

/// 一类消息在一段时间里的合计。字节数只含请求和回复本身，不含加密、分帧和重发的开销。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// 完成的请求数，成败都算。
    pub requests: u64,
    /// 其中失败的，包括服务端回“忙”、超时，以及收到了却用不上的。
    pub failed: u64,
    /// 发出的字节。
    pub sent: u64,
    /// 收到的回复字节。
    pub received: u64,
    /// 从发出到开始收到回复，最久的一次。含排队、建连和重试。
    pub slowest: Duration,
}

/// 一个会话的收发统计，经 [`Session::traffic`](crate::Session::traffic) 取得。
#[derive(Debug, Default)]
pub struct Traffic(Mutex<BTreeMap<&'static str, Tally>>);

/// 消息标签对应的名字。新增请求时在这里加一行，没登记的归到 `other`。
const KINDS: &[(&[u8; 4], &str)] = &[
    (crate::REQUEST, "probe"),
    (crate::snapshot::REQUEST, "snapshot"),
    (crate::sync::REQUEST, "chunks"),
    (crate::sync::batch::BATCH_REQUEST, "chunks"),
    (crate::sync::ACTOR_REQUEST, "actors"),
    (crate::sync::PARTITION_REQUEST, "partition"),
    (crate::authority::INTEREST_REQUEST, "interest"),
    (crate::authority::SPAWN_REQUEST, "spawn"),
    (crate::authority::QUERY_REQUEST, "recovery"),
    (crate::authority::REQUIREMENTS_REQUEST, "packs"),
    (crate::authority::CMD_REQUEST, "commands"),
    (crate::authority::SERVER_CMD_REQUEST, "console"),
    (crate::authority::PRESENCE_REQUEST, "players"),
    (crate::authority::ROSTER_REQUEST, "roster"),
    (crate::authority::CHAT_SEND_REQUEST, "chat"),
    (crate::authority::CHAT_POLL_REQUEST, "chat"),
    (crate::authority::INV_REQUEST, "inventory"),
    (crate::authority::CHEST_REQUEST, "chest"),
    (crate::authority::FACTORY_REQUEST, "machine"),
    (crate::authority::VAULT_REQUEST, "vault"),
    (crate::authority::CARGO_REQUEST, "cargo"),
    (crate::authority::DEATH_REQUEST, "death"),
    (crate::authority::news::NEWS_REQUEST, "news"),
    (crate::authority::DECKS_REQUEST, "rings"),
    (crate::authority::VEHICLE_REQUEST, "vehicles"),
    (crate::authority::HELM_REQUEST, "helm"),
    (crate::authority::MOTION_REQUEST, "motions"),
    (crate::authority::WILDLIFE_REQUEST, "wildlife"),
];

fn kind_of(query: &[u8]) -> &'static str {
    let known = KINDS.iter().find(|(tag, _)| query.starts_with(*tag));
    known.map_or("other", |(_, name)| name)
}

impl Traffic {
    /// 取走上次取之后的合计，按名字排列。那之后没有动静的不在里面。
    pub fn take(&self) -> BTreeMap<&'static str, Tally> {
        std::mem::take(&mut *self.lock())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<&'static str, Tally>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 回复收到了，但内容用不上。`kind` 是统计里的名字。
    pub fn rejected(&self, kind: &'static str) {
        self.lock().entry(kind).or_default().failed += 1;
    }

    /// 记一次请求的结局。
    pub(crate) fn asked(&self, query: &[u8], since: Instant, ok: bool) {
        let mut all = self.lock();
        let t = all.entry(kind_of(query)).or_default();
        t.requests += 1;
        t.failed += u64::from(!ok);
        t.sent += query.len() as u64;
        t.slowest = t.slowest.max(since.elapsed());
    }
}

/// 边读边数的回复体。读到一半就丢弃时，只计读过的部分。
pub(crate) struct Counted<R> {
    inner: R,
    kind: &'static str,
    bytes: u64,
    traffic: Arc<Traffic>,
}

impl<R> Counted<R> {
    pub(crate) fn new(inner: R, query: &[u8], traffic: Arc<Traffic>) -> Self {
        Self {
            inner,
            kind: kind_of(query),
            bytes: 0,
            traffic,
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for Counted<R> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        let before = buf.filled().len();
        let done = Pin::new(&mut this.inner).poll_read(cx, buf);
        this.bytes += (buf.filled().len() - before) as u64;
        done
    }
}

impl<R> Drop for Counted<R> {
    fn drop(&mut self) {
        if self.bytes > 0 {
            self.traffic.lock().entry(self.kind).or_default().received += self.bytes;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    #[test]
    fn every_tag_is_listed_once() {
        for (i, (tag, _)) in KINDS.iter().enumerate() {
            assert!(KINDS[..i].iter().all(|(t, _)| t != tag));
        }
        assert_eq!(kind_of(b"????"), "other");
    }

    #[tokio::test]
    async fn counts_what_was_read_and_starts_over_after_take() {
        let traffic = Arc::new(Traffic::default());
        let query = crate::authority::INV_REQUEST;
        traffic.asked(query, Instant::now(), true);
        traffic.asked(query, Instant::now(), false);
        let mut body = Counted::new(&[7u8; 100][..], query, traffic.clone());
        body.read_exact(&mut [0; 60]).await.unwrap();
        drop(body);
        let seen = traffic.take()["inventory"];
        assert_eq!((seen.requests, seen.failed), (2, 1));
        assert_eq!((seen.sent, seen.received), (8, 60));
        assert!(traffic.take().is_empty());
    }
}
