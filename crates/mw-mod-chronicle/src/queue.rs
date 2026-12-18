//! 每个基地独立使用发件箱限流，首次投递和重试共用同一个投递号。
use super::{Channel, ChronicleChanged, Delivery, Pending};
use mw_bridge::{Backoff, BridgeEvent, EventKind};
use mw_chronicle::DEFAULT_RETENTION_MS;
use mw_runtime::Context;
impl Channel {
    pub fn due(&self) -> Option<u64> {
        [self.poll_at, self.notify_at, self.prune_at]
            .into_iter()
            .flatten()
            .chain(self.pending.values().map(|p| p.at))
            .min()
    }
    pub fn changed(&mut self, now: u64) {
        self.notify_at = now.checked_add(1);
        if self.prune_at.is_none() {
            self.prune_at = now.checked_add(DEFAULT_RETENTION_MS + 1);
        }
    }
    pub fn enqueue(&mut self, now: u64, id: u64, key: &str, amount: u64) -> Result<(), String> {
        let kind = match key {
            "lost" => EventKind::PowerLost,
            "back" => EventKind::PowerBack,
            "full" => EventKind::StoreFull,
            "starved" => EventKind::Starved,
            "done" => EventKind::OrderDone,
            "late" => EventKind::OrderLate,
            "request" => EventKind::RequestPosted,
            "closed" => EventKind::RequestClosed,
            _ => return Err("通道只接收白名单中的业务事件".into()),
        };
        let payload = format!("{key} {amount}");
        if id == 0 || id < self.last_event || id == self.last_event && payload != self.last_payload
        {
            return Err("事件序号倒退或同号异内容".into());
        }
        if id == self.last_event {
            return Ok(());
        }
        let next = now.checked_add(3000).ok_or("无法安排轮询")?;
        self.queue.push(BridgeEvent {
            at_ms: now,
            base_name: self.name.clone(),
            kind,
            amount,
            author: None,
            text: None,
        });
        self.poll_at.get_or_insert(next);
        self.last_event = id;
        self.last_payload = payload;
        Ok(())
    }
    pub fn tick(&mut self, base: u32, ctx: &mut Context<'_>) {
        let now = ctx.now_ms();
        if self.prune_at.is_some_and(|n| n <= now) {
            self.history.prune(now, DEFAULT_RETENTION_MS);
            self.prune_at = self
                .history
                .query(base, 0, now)
                .first()
                .and_then(|c| c.at_ms.checked_add(DEFAULT_RETENTION_MS + 1));
            self.notify_at = Some(now);
        }
        if self.notify_at.is_some_and(|n| n <= now) {
            ctx.emit(ChronicleChanged {
                at_ms: now,
                base,
                changes: self.history.len(base),
            });
            self.notify_at = None;
        }
        if self.poll_at.is_some_and(|n| n <= now) {
            let batch = self.queue.poll(now, 0);
            // 一次取走所有原文后可能还有一条汇总，等下一枚令牌再取。
            self.poll_at = if batch.is_empty() {
                None
            } else {
                now.checked_add(3000)
            };
            for text in batch {
                let Some(id) = self.last_delivery.checked_add(1) else {
                    self.expired = self.expired.saturating_add(1);
                    continue;
                };
                self.last_delivery = id;
                self.pending.insert(
                    id,
                    Pending {
                        attempt: 0,
                        at: now,
                        text,
                    },
                );
            }
        }
        self.pending.retain(|&seq, p| {
            if p.at > now {
                return true;
            }
            p.attempt += 1;
            let Some(next) = Backoff::delay_ms(p.attempt).and_then(|dt| now.checked_add(dt)) else {
                self.expired = self.expired.saturating_add(1);
                return false;
            };
            ctx.emit(Delivery {
                base,
                seq,
                attempt: p.attempt,
                text: p.text.clone(),
            });
            p.at = next;
            true
        });
    }
}
