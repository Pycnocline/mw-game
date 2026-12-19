//! 通知 FIFO 队列：同帧多条通知按入队顺序逐条展示，不互相覆盖丢失。

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// 默认单条通知展示时长。
pub const DEFAULT_NOTICE_TTL: Duration = Duration::from_secs(3);

/// 通知 FIFO 队列。
///
/// 同帧入队的多条通知按先入先出顺序展示；上一条过期或主动清除后，
/// 下一条才开始计时展示，避免同帧批量错误只剩最后一条。
#[derive(Debug, Clone, Default)]
pub struct NoticeQueue {
    current: Option<(String, Instant)>,
    pending: VecDeque<(String, Duration)>,
}

impl NoticeQueue {
    /// 创建空通知队列。
    pub fn new() -> Self {
        Self::default()
    }

    /// 以默认展示时长将一条通知加入队尾；空字符串会被忽略。
    pub fn push(&mut self, text: impl Into<String>, now: Instant) {
        self.push_for(text, DEFAULT_NOTICE_TTL, now);
    }

    /// 以指定展示时长将一条通知加入队尾；空字符串会被忽略。
    pub fn push_for(&mut self, text: impl Into<String>, ttl: Duration, now: Instant) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        if self.current.is_none() {
            self.current = Some((text, now + ttl));
        } else {
            self.pending.push_back((text, ttl));
        }
    }

    /// 若与当前展示项或队尾待展示项完全相同则跳过，避免重复告警刷屏。
    pub fn push_dedup(&mut self, text: impl Into<String>, ttl: Duration, now: Instant) {
        let text = text.into();
        if text.is_empty() {
            return;
        }
        self.advance(now);
        let dup_current = self.current.as_ref().is_some_and(|(cur, _)| cur == &text);
        let dup_last = self.pending.back().is_some_and(|(last, _)| last == &text);
        if dup_current || dup_last {
            return;
        }
        self.push_for(text, ttl, now);
    }

    /// 按顺序将多条通知以默认展示时长入队。
    pub fn extend<I>(&mut self, items: I, now: Instant)
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        for item in items {
            self.push(item, now);
        }
    }

    /// 清理已过期的队首通知，返回当前应展示的文本。
    pub fn current(&mut self, now: Instant) -> Option<&str> {
        self.advance(now);
        self.current.as_ref().map(|(text, _)| text.as_str())
    }

    /// 主动关闭当前通知，若队列中还有下一条则立即切换并重新计时。
    pub fn dismiss(&mut self, now: Instant) {
        self.current = self
            .pending
            .pop_front()
            .map(|(text, ttl)| (text, now + ttl));
    }

    /// 当前队列中剩余通知总数（含正在展示的一条）。
    pub fn len(&self) -> usize {
        usize::from(self.current.is_some()) + self.pending.len()
    }

    /// 等待展示的通知数量（不含正在展示的一条）。
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// 是否没有任何正在展示或等待展示的通知。
    pub fn is_empty(&self) -> bool {
        self.current.is_none() && self.pending.is_empty()
    }

    fn advance(&mut self, now: Instant) {
        while let Some((_, expires_at)) = &self.current {
            if now < *expires_at {
                break;
            }
            self.current = self
                .pending
                .pop_front()
                .map(|(text, ttl)| (text, now + ttl));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_frame_notices_display_in_fifo_order_without_loss() {
        let mut q = NoticeQueue::new();
        let t0 = Instant::now();
        let ttl = Duration::from_secs(3);

        q.push_for("第一条：存档失败", ttl, t0);
        q.push_for("第二条：区域损坏", ttl, t0);
        q.push_for("第三条：背包损坏", ttl, t0);

        assert_eq!(q.len(), 3);
        assert_eq!(q.pending_len(), 2);
        assert_eq!(q.current(t0), Some("第一条：存档失败"));
        assert_eq!(
            q.current(t0 + Duration::from_secs(2)),
            Some("第一条：存档失败")
        );

        let t1 = t0 + Duration::from_secs(3);
        assert_eq!(q.current(t1), Some("第二条：区域损坏"));
        assert_eq!(
            q.current(t1 + Duration::from_secs(2)),
            Some("第二条：区域损坏")
        );

        let t2 = t1 + Duration::from_secs(3);
        assert_eq!(q.current(t2), Some("第三条：背包损坏"));

        let t3 = t2 + Duration::from_secs(3);
        assert_eq!(q.current(t3), None);
        assert!(q.is_empty());
    }

    #[test]
    fn ignores_empty_strings_and_supports_dismiss_and_dedup() {
        let mut q = NoticeQueue::new();
        let t0 = Instant::now();
        let ttl = Duration::from_secs(2);

        q.push_for("", ttl, t0);
        assert!(q.is_empty());

        q.push_dedup("警告 A", ttl, t0);
        q.push_dedup("警告 A", ttl, t0);
        q.push_dedup("警告 B", ttl, t0);
        q.push_dedup("警告 B", ttl, t0);
        assert_eq!(q.len(), 2);
        assert_eq!(q.current(t0), Some("警告 A"));

        q.dismiss(t0 + Duration::from_millis(500));
        assert_eq!(q.current(t0 + Duration::from_millis(500)), Some("警告 B"));
        assert_eq!(q.current(t0 + Duration::from_millis(2499)), Some("警告 B"));
        assert_eq!(q.current(t0 + Duration::from_millis(2500)), None);
    }

    #[test]
    fn extend_enqueues_distinct_and_repeated_messages_losslessly() {
        let mut q = NoticeQueue::new();
        let t0 = Instant::now();
        q.extend(["A", "B", "A"], t0);
        assert_eq!(q.len(), 3);
        assert_eq!(q.current(t0), Some("A"));
        q.dismiss(t0);
        assert_eq!(q.current(t0), Some("B"));
        q.dismiss(t0);
        assert_eq!(q.current(t0), Some("A"));
    }
}
