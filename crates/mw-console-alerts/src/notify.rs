use crate::{save::pairs, Alert, AlertKind, Key, Notification, Severity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Window {
    start_ms: u64,
    repeats: u32,
    severity: Severity,
}
impl Window {
    fn summary(self, key: Key, window_ms: u64) -> Option<Notification> {
        (self.repeats > 0).then(|| Notification {
            key,
            at_ms: self.start_ms.saturating_add(window_ms),
            count: self.repeats,
            summary: true,
            resolved: false,
            severity: self.severity,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notifier {
    window_ms: u64,
    #[serde(with = "pairs")]
    windows: BTreeMap<Key, Window>,
    pending: Vec<Notification>,
}
impl Notifier {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window_ms,
            windows: BTreeMap::new(),
            pending: Vec::new(),
        }
    }
    /// 按告警时间顺序写入。恢复通知独立发送，保留原有的合并窗口。
    pub fn push(&mut self, a: Alert) -> Option<Notification> {
        let Alert {
            key,
            at_ms,
            severity,
            ..
        } = a;
        let resolved = a.kind == AlertKind::Resolved;
        if !resolved && self.window_ms > 0 {
            if let Some(w) = self.windows.get_mut(&key) {
                if at_ms.saturating_sub(w.start_ms) < self.window_ms {
                    w.repeats = w.repeats.saturating_add(1);
                    return None;
                }
                // 若新窗口先于定时 flush 到来，旧汇总仍须可取。
                self.pending.extend(w.summary(key, self.window_ms));
            }
            self.windows.insert(
                key,
                Window {
                    start_ms: at_ms,
                    repeats: 0,
                    severity,
                },
            );
        }
        Some(Notification {
            key,
            at_ms,
            count: 1,
            summary: false,
            resolved,
            severity,
        })
    }

    pub fn flush(&mut self, now_ms: u64) -> Vec<Notification> {
        self.windows.retain(|&k, w| {
            if now_ms.saturating_sub(w.start_ms) < self.window_ms {
                return true;
            }
            self.pending.extend(w.summary(k, self.window_ms));
            false
        });
        let mut ready = Vec::new();
        self.pending.retain(|n| {
            if n.at_ms <= now_ms {
                ready.push(*n);
                false
            } else {
                true
            }
        });
        ready.sort_by_key(|n| (n.at_ms, n.key));
        ready
    }
    pub(crate) fn valid(&self) -> bool {
        (self.window_ms > 0 || self.windows.is_empty())
            && self
                .pending
                .iter()
                .all(|n| n.summary && !n.resolved && n.count > 0)
    }
}
