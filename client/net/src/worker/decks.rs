//! 附近会动的大环：定期取清单，没见过的、改过的先取方块再报给主线程。
use super::{Duration, Instant, SessionEvent, Worker};
use std::collections::{BTreeMap, BTreeSet};

/// 多久取一次清单。环匀速转，客户端自己往下算，这里只校对时间和增减。
const INTERVAL: Duration = Duration::from_secs(1);
/// 附近有环时取得勤一些，别人的挖放才看得及时。
const CLOSE_INTERVAL: Duration = Duration::from_millis(300);

/// 断线或换维度时整份清空，编号只在一个维度里唯一。
#[derive(Default)]
pub(super) struct Decks {
    /// 手里有哪几座，各是哪一版。
    have: BTreeMap<u32, u64>,
    last: Option<Instant>,
}

impl Worker {
    /// 服务端不认这个查询时静默跳过：看不见环，不影响其他同步。
    pub(super) async fn sync_decks(&mut self) {
        let interval = if self.decks.have.is_empty() {
            INTERVAL
        } else {
            CLOSE_INTERVAL
        };
        if self.decks.last.is_some_and(|t| t.elapsed() < interval) {
            return;
        }
        self.decks.last = Some(Instant::now());
        let Ok(mut list) = self.client.fetch_decks(self.cfg.mode).await else {
            return;
        };
        let received = Instant::now();
        let listed: BTreeSet<u32> = list.rings.iter().map(|r| r.key).collect();
        self.decks.have.retain(|key, _| listed.contains(key));
        for ring in &list.rings {
            let (space, since) = (ring.key, self.decks.have.get(&ring.key).copied());
            if since == Some(ring.revision) {
                continue;
            }
            let ask = self
                .client
                .fetch_deck_blocks(self.cfg.mode, space, since.unwrap_or(0));
            if let Ok(patch) = ask.await {
                self.decks.have.insert(space, patch.revision);
                let change = patch.change;
                self.emit(SessionEvent::DeckBlocks { space, change });
            }
        }
        // 方块没取到的下一轮再说。
        list.rings.retain(|r| self.decks.have.contains_key(&r.key));
        self.emit(SessionEvent::Decks { list, received });
    }
}
