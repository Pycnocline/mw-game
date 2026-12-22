//! 附近会动的大环：定期取清单，没见过的先取方块再报给主线程。
use super::{Duration, Instant, SessionEvent, Worker};
use std::collections::BTreeSet;

/// 多久取一次清单。环匀速转，客户端自己往下算，这里只校对时间和增减。
const INTERVAL: Duration = Duration::from_secs(1);

/// 断线或换维度时整份清空，编号只在一个维度里唯一。
#[derive(Default)]
pub(super) struct Decks {
    have: BTreeSet<u32>,
    last: Option<Instant>,
}

impl Worker {
    /// 服务端不认这个查询时静默跳过：看不见环，不影响其他同步。
    pub(super) async fn sync_decks(&mut self) {
        if self.decks.last.is_some_and(|t| t.elapsed() < INTERVAL) {
            return;
        }
        self.decks.last = Some(Instant::now());
        let Ok(mut list) = self.client.fetch_decks(self.cfg.mode).await else {
            return;
        };
        let received = Instant::now();
        let listed: BTreeSet<u32> = list.rings.iter().map(|(key, _)| *key).collect();
        self.decks.have.retain(|key| listed.contains(key));
        for &space in &listed {
            if self.decks.have.contains(&space) {
                continue;
            }
            if let Ok(blocks) = self.client.fetch_deck_blocks(self.cfg.mode, space).await {
                self.decks.have.insert(space);
                self.emit(SessionEvent::DeckBlocks { space, blocks });
            }
        }
        // 方块没取到的下一轮再说。
        list.rings.retain(|(key, _)| self.decks.have.contains(key));
        self.emit(SessionEvent::Decks { list, received });
    }
}
