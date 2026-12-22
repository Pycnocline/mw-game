//! 场景回执从交给传输层到写出结束、失败或取消期间的引用和计量。
use std::sync::{
    atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    Arc,
};

/// 两种传输共用的在途场景字节计数。每个请求按完整回复计，独立于缓存预算。
#[derive(Default)]
pub struct SceneReplyMetrics {
    current: AtomicUsize,
    peak: AtomicUsize,
    hits: AtomicU64,
    stale: AtomicU64,
    fresh: AtomicU64,
}

impl SceneReplyMetrics {
    /// 依次为当前和峰值在途字节。同帧多次发送会重复计数，不含传输层自己的缓冲。
    pub fn snapshot(&self) -> (usize, usize) {
        let current = self.current.load(Relaxed);
        (current, self.peak.load(Relaxed).max(current))
    }

    /// 完成的新读取、逐字节验证通过的重放、要求重新同步的次数。排除冲突和授权失败。
    pub fn outcomes(&self) -> (u64, u64, u64) {
        (
            self.fresh.load(Relaxed),
            self.hits.load(Relaxed),
            self.stale.load(Relaxed),
        )
    }

    pub(super) fn record_stale(&self) {
        self.stale.fetch_add(1, Relaxed);
    }

    pub(super) fn sending(self: &Arc<Self>, bytes: Arc<[u8]>, replay: bool) -> SceneReply {
        let counter = if replay { &self.hits } else { &self.fresh };
        counter.fetch_add(1, Relaxed);
        let current = self.current.fetch_add(bytes.len(), Relaxed) + bytes.len();
        self.peak.fetch_max(current, Relaxed);
        SceneReply {
            bytes,
            metrics: self.clone(),
        }
    }
}

pub(crate) struct SceneReply {
    pub(crate) bytes: Arc<[u8]>,
    metrics: Arc<SceneReplyMetrics>,
}

impl Drop for SceneReply {
    fn drop(&mut self) {
        self.metrics.current.fetch_sub(self.bytes.len(), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        frame::RESP,
        serve::Handlers,
        serve_tcp::answer,
        sync::{Publication, Scene, SyncService, REQUEST},
        Limiter, Limits,
    };
    use mw_session::{LedgerConfig, PlayerId, ReceiptLedger};
    use mw_wire::{try_seal, Kind, WIRE_VERSION};
    use mw_world::{ChunkPos, NameTable};
    use std::sync::Arc;
    use tokio::io::AsyncReadExt;

    #[tokio::test]
    async fn uncached_scene_is_charged_until_the_blocked_send_is_cancelled() {
        let scene = Scene {
            pos: ChunkPos::new(0, 0, 0),
            revision: 1,
            chunk: Default::default(),
            entities: Default::default(),
            tones: None,
        };
        let names = Arc::new(NameTable::from_names(vec!["base:air".into()]));
        let published = Publication::new(scene, names).unwrap();
        let ledger = ReceiptLedger::new(LedgerConfig {
            per_player: 0,
            total: 0,
            ..Default::default()
        });
        let service = SyncService::with_ledger(
            |_, _| Some((PlayerId(1), 1)),
            move |_, _| Some(published.clone()),
            ledger.clone(),
        );
        let metrics = service.reply_metrics();
        let handlers = Handlers {
            sync: Some(Arc::new(service)),
            ..Handlers::default()
        };
        let limiter = Limiter::new(Limits::default());
        let mut body = vec![0; 52];
        body[0] = 1;
        body.extend(crate::dimension::DimScope::main().encode());
        let query = try_seal(WIRE_VERSION, Kind::Request, &body).unwrap();
        let mut request = REQUEST.to_vec();
        request.extend([7; 32]);
        request.extend((query.len() as u32).to_le_bytes());
        request.extend(query);

        // 对端只接收帧头，收到头部以后写操作一定还在等待。
        let (mut sender, mut receiver) = tokio::io::duplex(5);
        let addr = "127.0.0.1".parse().unwrap();
        let mut pending = Box::pin(answer(&mut sender, &request, addr, &handlers, &limiter));
        let mut header = [0; 5];
        tokio::select! {
            _ = &mut pending => panic!("unexpected completion"),
            result = receiver.read_exact(&mut header) => result.unwrap(),
        };
        assert_eq!(header[0], RESP);
        let len = u32::from_le_bytes(header[1..].try_into().unwrap()) as usize;
        let bytes = len - 1; // 去掉传输层状态字节。
        assert!(bytes > 0);
        assert_eq!(ledger.total_bytes(), 0);
        assert_eq!(metrics.snapshot(), (bytes, bytes));
        drop(pending);
        assert_eq!(metrics.snapshot(), (0, bytes));
        assert_eq!(limiter.requests_in_flight(), 0);
    }
}
