//! 附近会动的大环：定期取清单，没见过的、改过的先取方块再报给主线程。
use super::polls::Polled;
use super::{Duration, Instant, SessionEvent, Worker};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;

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
    /// 到点了才有活。服务端不认这个查询时静默跳过：看不见环，不影响其他同步。
    pub(super) fn decks_job(&mut self) -> Option<impl Future<Output = Polled> + Send + 'static> {
        let interval = if self.decks.have.is_empty() {
            INTERVAL
        } else {
            CLOSE_INTERVAL
        };
        if self.decks.last.is_some_and(|t| t.elapsed() < interval) {
            return None;
        }
        self.decks.last = Some(Instant::now());
        let mut state = Decks {
            have: self.decks.have.clone(),
            last: self.decks.last,
        };
        let (client, mode) = (self.client.clone(), self.cfg.mode);
        Some(async move {
            let mut events = Vec::new();
            let Ok(mut list) = client.fetch_decks(mode).await else {
                return Polled::Decks(Box::new(state), events);
            };
            let received = Instant::now();
            let listed: BTreeSet<u32> = list.rings.iter().map(|r| r.key).collect();
            state.have.retain(|key, _| listed.contains(key));
            for ring in &list.rings {
                let (space, since) = (ring.key, state.have.get(&ring.key).copied());
                if since == Some(ring.revision) {
                    continue;
                }
                let ask = client.fetch_deck_blocks(mode, space, since.unwrap_or(0));
                if let Ok(patch) = ask.await {
                    state.have.insert(space, patch.revision);
                    let change = patch.change;
                    events.push(SessionEvent::DeckBlocks { space, change });
                }
            }
            // 方块没取到的下一轮再说。
            list.rings.retain(|r| state.have.contains_key(&r.key));
            events.push(SessionEvent::Decks { list, received });
            Polled::Decks(Box::new(state), events)
        })
    }
}
