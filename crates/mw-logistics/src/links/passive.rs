//! 无泵物品线。入口已有货且没有滞留包裹时，下一段到期前两端都不可达。
//! 这时只记到期时刻，等到期、存档或换线时才补齐进度。

use crate::belt::LineState;
use crate::client::{ItemLink, Shared};
use mw_power::{LoadReq, Power, PowerClient};
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

#[derive(Default)]
struct Schedule {
    lines: Vec<ItemLink>,
    // 需要尝试取货或重试交付的线，同一毫秒内的每次回调都要按原顺序处理。
    ready: Vec<usize>,
    // 其余线各自在一个到期桶里，换线时整个索引失效。
    due: BTreeMap<u64, Vec<usize>>,
    now: u64,
}

impl Schedule {
    fn advance(&mut self, now: u64) {
        // 同一时刻开工可能腾出空间。没有休眠线时连续扫描，下一次时间推进
        // 再分桶，避免空管或全线堵塞时在每次回调中都重建索引。
        if now == self.now && self.due.is_empty() {
            for line in &mut self.lines {
                line.deliver(now);
            }
            return;
        }
        self.now = now.max(self.now);
        let mut wake = false;
        while self.due.first_key_value().is_some_and(|(&t, _)| t <= now) {
            self.ready.extend(self.due.pop_first().unwrap().1);
            wake = true;
        }
        if self.ready.is_empty() {
            return;
        }
        if wake {
            // 可能有多条线抢同一个箱子。到期顺序不替代原有的端口访问顺序。
            self.ready.sort_unstable();
        }
        self.ready.retain(|&i| {
            let link = &mut self.lines[i];
            link.deliver(now);
            if !link.line.advance_in_flight(0, false) {
                return true;
            }
            let Some(t) = link.line.next_event_ms() else {
                return true;
            };
            self.due.entry(t).or_default().push(i);
            false
        });
    }

    fn materialize(&mut self) {
        for link in &mut self.lines {
            let dt = self.now.saturating_sub(link.line.now_ms());
            if dt != 0 {
                // 只有未到期的包裹可能落后。这里不可读写端口或提前投递。
                assert!(link.line.advance_in_flight(dt, false));
            }
        }
    }
}

/// 世界无泵管网及其时钟接口。克隆的句柄共享货物与到期索引。
/// 有泵或有流体的管网继续使用通用的 [`super::LinkSet`]。
#[derive(Clone, Default)]
pub struct PassiveItems(Shared<Schedule>);

impl PassiveItems {
    /// 安装一组无泵物品线，返回的旧线含截至最近一次推进的全部进度。
    /// 传入带泵的线会触发断言，避免静默忽略供电和抽取脉冲。
    pub fn replace(&self, lines: Vec<ItemLink>) -> Vec<ItemLink> {
        assert!(lines.iter().all(|l| l.pump.is_none()));
        let mut s = self.0.write().unwrap_or_else(|e| e.into_inner());
        s.materialize();
        s.ready.clear();
        s.ready.extend(0..lines.len());
        s.due.clear();
        s.now = 0;
        std::mem::replace(&mut s.lines, lines)
    }

    /// 按安装顺序复制管线状态，补齐当前时钟的段内进度后再交给调用方。
    pub fn capture(&self) -> Vec<LineState> {
        let mut s = self.0.write().unwrap_or_else(|e| e.into_inner());
        s.materialize();
        s.lines.iter().map(|l| l.line.capture()).collect()
    }

    /// 在途总量不受段内进度影响，无需补算。
    pub fn in_transit(&self) -> u32 {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .lines
            .iter()
            .map(|l| l.line.in_transit())
            .sum()
    }
}

impl PowerClient for PassiveItems {
    fn requests(&self, _: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        let s = self.0.read().unwrap_or_else(|e| e.into_inner());
        let later = s
            .due
            .range((Excluded(now), Unbounded))
            .next()
            .map(|(&t, _)| t);
        s.ready
            .iter()
            .filter_map(|&i| s.lines[i].next_event_ms(now))
            .chain(later)
            .min()
    }

    fn deliver(&mut self, now: u64) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .advance(now);
    }

    fn step(&mut self, now: u64, _: &[Power]) {
        self.deliver(now);
    }
}
