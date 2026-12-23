//! 无泵物品线。入口已有货且没有滞留包裹时，下一段到期前两端都不可达。
//! 这时只记到期时刻，等到期、存档或换线时才补齐进度。
//! 空线的来源若能报告补货（[`crate::store::ItemStore::supply_watch`]），补货前也不再去取。

use crate::belt::LineState;
use crate::client::{ItemLink, Shared};
use crate::store::ItemStore;
use mw_power::{LoadReq, Power, PowerClient};
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// 空线对来源的观察。
#[derive(Default)]
struct Idle {
    supply: Option<Arc<AtomicU64>>,
    // 问过会不会报告补货的来源。线直接换了来源就要重新问。
    src: Option<Shared<dyn ItemStore>>,
    // 上次取空之前来源的补货计数。
    seen: u64,
    // 线是空的，且上次取货时来源给不出东西。
    empty: bool,
}

impl Idle {
    fn count(&self) -> u64 {
        let supply = self.supply.as_ref();
        supply.map_or(0, |s| s.load(Ordering::Acquire))
    }

    fn knows(&self, link: &ItemLink) -> bool {
        self.src.as_ref().is_some_and(|s| Arc::ptr_eq(s, &link.src))
    }

    /// 线仍是空的，也没有装泵。线可以被直接改动，所以每次都看。
    fn still_empty(&self, link: &ItemLink) -> bool {
        self.empty && link.pump.is_none() && link.line.is_empty()
    }

    fn rests(&self, link: &ItemLink) -> bool {
        self.empty && self.count() == self.seen && self.knows(link) && self.still_empty(link)
    }

    /// 处理完一条线后记下它是否空着。`before` 是处理前的计数。
    fn note(&mut self, link: &ItemLink, before: u64) {
        // 名单和限量随时可能放宽，这两种线照常每次都问。
        self.empty = link.pump.is_none()
            && link.line.limit.is_none()
            && link.line.whitelist.is_empty()
            && link.line.is_empty();
        self.seen = before;
        if !self.empty {
            return;
        }
        if !self.knows(link) {
            self.src = Some(link.src.clone());
            let src = link.src.read().unwrap_or_else(|e| e.into_inner());
            self.supply = src.supply_watch();
            // 刚拿到计数，不知道取空时是多少，下次再取一回。
            self.empty = false;
        }
        self.empty &= self.supply.is_some();
    }
}

/// 休眠索引：每次回调只处理需要尝试取货或重试交付的线，其余线在到期桶里等到期。
/// 带泵的线永远留在待处理里，由泵的脉冲和供电申请驱动。
#[derive(Default)]
pub(crate) struct Sleepers {
    // 需要尝试取货或重试交付的线，同一毫秒内的每次回调都要按原顺序处理。
    ready: Vec<usize>,
    // 其余线各自在一个到期桶里，换线时整个索引失效。
    due: BTreeMap<u64, Vec<usize>>,
    now: u64,
    // 与线一一对应。
    idle: Vec<Idle>,
    // 已索引的线数。线集被直接增删时与实际不符，索引整体重建。
    known: usize,
}

impl Sleepers {
    /// 换线后重新索引：所有线先进入待处理。
    pub(crate) fn reset(&mut self, count: usize) {
        self.ready.clear();
        self.ready.extend(0..count);
        self.due.clear();
        self.now = 0;
        self.idle.clear();
        self.idle.resize_with(count, Idle::default);
        self.known = count;
    }

    pub(crate) fn advance(&mut self, lines: &mut [ItemLink], now: u64) {
        self.advance_with(lines, now, |link| link.deliver(now));
    }

    /// 与 [`Self::advance`] 相同，但每次处理一条线时交给 `visit`，
    /// 供泵的脉冲在原来的线序里穿插。
    pub(crate) fn advance_with(
        &mut self,
        lines: &mut [ItemLink],
        now: u64,
        mut visit: impl FnMut(&mut ItemLink),
    ) {
        if self.known != lines.len() {
            self.reset(lines.len());
        }
        // 同一时刻开工可能腾出空间。没有休眠线时连续扫描，下一次时间推进
        // 再分桶，避免空管或全线堵塞时在每次回调中都重建索引。
        let last = self.now;
        let mut visit = |link: &mut ItemLink, idle: &mut Idle| {
            if idle.rests(link) {
                return false;
            }
            if idle.empty {
                // 补货前的每次回调都取不到货，从上一次回调的时刻接着走。
                link.line.coast(last.saturating_sub(link.line.now_ms()));
            }
            let before = idle.count();
            visit(link);
            idle.note(link, before);
            true
        };
        if now == self.now && self.due.is_empty() {
            for (link, idle) in lines.iter_mut().zip(&mut self.idle) {
                visit(link, idle);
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
        let (due, idle) = (&mut self.due, &mut self.idle);
        self.ready.retain(|&i| {
            let link = &mut lines[i];
            if !visit(link, &mut idle[i]) {
                return true;
            }
            if link.pump.is_some() || !link.line.advance_in_flight(0, false) {
                return true;
            }
            let Some(t) = link.line.next_event_ms() else {
                return true;
            };
            due.entry(t).or_default().push(i);
            false
        });
    }

    /// 把休眠线的段内进度补到当前时钟。只动未到期的包裹，不碰端口。
    pub(crate) fn materialize(&mut self, lines: &mut [ItemLink]) {
        for link in lines {
            let dt = self.now.saturating_sub(link.line.now_ms());
            if link.line.is_empty() {
                link.line.coast(dt);
            } else if dt != 0 && link.pump.is_none() {
                assert!(link.line.advance_in_flight(dt, false));
            }
        }
    }

    pub(crate) fn next_event_ms(&self, lines: &[ItemLink], now: u64) -> Option<u64> {
        let later = self
            .due
            .range((Excluded(now), Unbounded))
            .next()
            .map(|(&t, _)| t);
        self.ready
            .iter()
            .filter_map(|&i| {
                let link = lines.get(i)?;
                let still = self.idle[i].still_empty(link);
                (!still).then(|| link.next_event_ms(now))?
            })
            .chain(later)
            .min()
    }
}

#[derive(Default)]
struct Schedule {
    lines: Vec<ItemLink>,
    sleepers: Sleepers,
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
        let Schedule {
            lines: old,
            sleepers,
        } = &mut *s;
        sleepers.materialize(old);
        sleepers.reset(lines.len());
        std::mem::replace(old, lines)
    }

    /// 按安装顺序复制管线状态，补齐当前时钟的段内进度后再交给调用方。
    pub fn capture(&self) -> Vec<LineState> {
        let mut s = self.0.write().unwrap_or_else(|e| e.into_inner());
        let Schedule { lines, sleepers } = &mut *s;
        sleepers.materialize(lines);
        lines.iter().map(|l| l.line.capture()).collect()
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
        s.sleepers.next_event_ms(&s.lines, now)
    }

    fn deliver(&mut self, now: u64) {
        let mut s = self.0.write().unwrap_or_else(|e| e.into_inner());
        let Schedule { lines, sleepers } = &mut *s;
        sleepers.advance(lines, now);
    }

    fn step(&mut self, now: u64, _: &[Power]) {
        self.deliver(now);
    }
}
