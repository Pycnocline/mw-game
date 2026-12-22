//! 流体线的休眠索引。能流动的线按 50 毫秒边界排队，一步没有任何变化的线休眠，
//! 直到两端储罐或端口授权变了才醒来。
//!
//! 每次回调仍按登记顺序处理。醒来的线先在两端不变的前提下补齐休眠期间的时钟和
//! 流量余量，再接着走。
//!
//! 结果与逐线轮询一致，前提是调用方改动两端以后重新询问 [`FluidSchedule::next_event_ms`]，
//! 并在它报告的每个时刻回调。逐线轮询时，堵住的线也报告每个边界，空闲的线（管内和来源
//! 都空）借这些回调走时钟，它从哪个边界起看见新来的液体由此决定。所以这里按相位
//! 统计堵住的线，推算轮询会有的最近一次回调。

mod phases;
mod remove;

use crate::client::FluidLink;
use crate::fluid::{FluidLine, FluidLineState, TICK_MS};
use crate::logistics_x_later::Epoch;
use crate::watch::{Bell, Queue};
use phases::Phases;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::Arc;

/// 一组流体线的调度表。线由调用方持有，下标就是处理次序。
///
/// 时钟由调用方决定，可以是游戏时间，也可以是只在流体步前进的虚拟时间。
/// 末尾追加线以后调用 [`Self::extend`]，拆一条线时调用 [`Self::remove`]，
/// 其余改动以后调用 [`Self::reset`]。
#[derive(Default)]
pub struct FluidSchedule {
    bells: Vec<Arc<Bell>>,
    /// 每条线的状态已经走到的时刻。
    seen: Vec<u64>,
    due: BTreeMap<u64, Vec<usize>>,
    queue: Arc<Queue>,
    /// 已从队列取出、等下一次回调处理的线。
    woken: Vec<usize>,
    /// 休眠时还有液体可动的线（堵住的线）的边界相位，空闲或醒着为空。
    stuck: Vec<Option<u8>>,
    /// 各相位上堵住的线数。
    phases: Phases,
    now: u64,
    /// 前多少条线经历过至少一次回调。其后的新线还没有补时钟的依据。
    started: usize,
    epochs: Vec<(Epoch, u64)>,
}

impl FluidSchedule {
    /// 登记过的线数。
    pub fn len(&self) -> usize {
        self.bells.len()
    }

    /// 没有登记任何线。
    pub fn is_empty(&self) -> bool {
        self.bells.is_empty()
    }

    /// 丢掉旧索引，重新登记全部线。`seen` 给出每条线的状态走到了哪个时刻。
    pub fn reset<L: AsRef<FluidLink>>(&mut self, lines: &[L], seen: impl Fn(&FluidLink) -> u64) {
        *self = Self::default();
        self.extend(lines, seen);
    }

    /// 登记表尾新增的线，旧线不动。新线在下一次回调处理。
    pub fn extend<L: AsRef<FluidLink>>(&mut self, lines: &[L], seen: impl Fn(&FluidLink) -> u64) {
        for (id, line) in lines.iter().enumerate().skip(self.len()) {
            let link = line.as_ref();
            let ends = [&link.src, &link.dst].map(|tank| {
                let tank = tank.read().unwrap_or_else(|e| e.into_inner());
                tank.watchers().share()
            });
            for epoch in link.line.permit_epochs() {
                if !self.epochs.iter().any(|(e, _)| e.same(epoch)) {
                    self.epochs.push((epoch.clone(), epoch.now()));
                }
            }
            self.bells.push(Bell::new(id, &self.queue, ends));
            self.stuck.push(None);
            self.seen.push(seen(link));
            self.due.entry(0).or_default().push(id);
        }
    }

    /// 走到 `now`。`visit` 收到下标、线和要推进的毫秒数，返回 [`crate::fluid::FluidLine::advance`]
    /// 的结果。同一次回调内按下标升序各处理一次，途中被叫醒而还没轮到的线也在本次处理。
    pub fn advance<L: AsRef<FluidLink> + AsMut<FluidLink>>(
        &mut self,
        lines: &mut [L],
        now: u64,
        mut visit: impl FnMut(usize, &mut L, u64) -> bool,
    ) {
        let (last, now) = (self.now, now.max(self.now));
        self.check_epochs();
        self.now = now;
        self.queue.drain_into(&mut self.woken);
        let mut todo = std::mem::take(&mut self.woken);
        let mut late: BinaryHeap<Reverse<usize>> = BinaryHeap::new();
        // 醒来的线截至上次回调都没有变化，先补到那一刻。
        for &id in &todo {
            self.catch_up(lines, id, last);
            if Self::idle(&lines[id]) {
                self.unstick(id);
            }
        }
        let mut prev = self.phases.latest(last, now);
        for &id in &todo {
            self.unstick(id);
        }
        while self.due.first_key_value().is_some_and(|(&t, _)| t <= now) {
            todo.append(&mut self.due.pop_first().expect("刚看过").1);
        }
        // 能流动的线有更早的边界，说明调用方跳过了事件，中间没有别的回调。
        let skipped = |id: &usize| {
            self.seen[*id] + self.until_tick(lines, *id) < now && !Self::idle(&lines[*id])
        };
        if prev > last && todo.iter().any(skipped) {
            prev = last;
        }
        if prev > last {
            // 空闲的线已在那次回调走过更早的边界，看不到之后的变化。
            for &id in &todo {
                let ms = prev.saturating_sub(self.seen[id]);
                if id < self.started && ms >= self.until_tick(lines, id) && Self::idle(&lines[id]) {
                    visit(id, &mut lines[id], ms);
                    self.seen[id] = prev;
                }
            }
        }
        todo.sort_unstable();
        let mut todo = todo.into_iter().peekable();
        let mut rung = Vec::new();
        loop {
            let id = match (todo.peek(), late.peek()) {
                (Some(&a), Some(&Reverse(b))) if b < a => late.pop().expect("刚看过").0,
                (Some(_), _) => todo.next().expect("刚看过"),
                (None, Some(_)) => late.pop().expect("刚看过").0,
                (None, None) => break,
            };
            let dt = now.saturating_sub(self.seen[id]);
            if dt < self.until_tick(lines, id) {
                if Self::idle(&lines[id]) {
                    self.sleep(lines, id);
                } else {
                    self.wait(lines, id);
                }
                continue;
            }
            let settled = visit(id, &mut lines[id], dt);
            self.seen[id] = self.seen[id].max(now);
            if settled || Self::idle(&lines[id]) {
                self.sleep(lines, id);
            } else {
                self.wait(lines, id);
            }
            self.queue.drain_into(&mut rung);
            for other in rung.drain(..) {
                if other > id {
                    self.catch_up(lines, other, prev);
                    self.unstick(other);
                    late.push(Reverse(other));
                } else {
                    self.woken.push(other);
                }
            }
        }
        self.started = self.len();
    }

    /// `now` 之后最近一条能流动的线走到边界的时刻。休眠的线没有事件。
    pub fn next_event_ms<L: AsRef<FluidLink>>(&self, lines: &[L], now: u64) -> Option<u64> {
        let event = |id: usize| {
            let link = lines.get(id)?.as_ref();
            if Self::idle(link) {
                return None;
            }
            let lag = self.lag(id);
            let pending = (link.line.pending_ms() + lag) % TICK_MS;
            let t = (self.seen[id] + lag).checked_add(TICK_MS - pending)?;
            (t > now).then_some(t)
        };
        let later = self.due.range((Excluded(now), Unbounded));
        let later = later.map(|(_, ids)| ids.iter().filter_map(|&id| event(id)).min());
        let stale = self.due.range(..=now).flat_map(|(_, ids)| ids);
        let near = stale.chain(&self.woken).filter_map(|&id| event(id)).min();
        let rung = self
            .queue
            .peek(|ids| ids.iter().filter_map(|&id| event(id)).min());
        // 授权刚变而还没有回调，睡着的线都可能重新流动。
        let opened = self
            .epochs
            .iter()
            .any(|(e, seen)| e.now() != *seen)
            .then(|| (0..self.len()).filter_map(event).min())
            .flatten();
        let soonest = [near, rung, opened, later.flatten().next()];
        soonest.into_iter().flatten().min()
    }

    /// 把每条线的时钟和余量补到上次回调的时刻，与逐线轮询的状态相同。不碰两端。
    pub fn materialize<L: AsRef<FluidLink> + AsMut<FluidLink>>(&mut self, lines: &mut [L]) {
        for id in 0..self.started.min(lines.len()) {
            self.catch_up(lines, id, self.now);
        }
    }

    /// 一条线补齐时钟后的存档状态，不改动线本身。
    pub fn capture(&self, id: usize, line: &FluidLine) -> FluidLineState {
        match self.lag(id) {
            0 => line.capture(),
            lag => {
                let mut line = line.clone();
                line.rest(lag);
                line.capture()
            }
        }
    }

    fn lag(&self, id: usize) -> u64 {
        if id < self.started {
            self.now.saturating_sub(self.seen[id])
        } else {
            0
        }
    }

    fn catch_up<L: AsMut<FluidLink>>(&mut self, lines: &mut [L], id: usize, to: u64) {
        let ms = to.saturating_sub(self.seen[id]);
        if ms > 0 {
            let line = &mut lines[id].as_mut().line;
            // 空闲的线每走一步都会清掉上一次的堵塞原因。
            if self.stuck[id].is_none() && line.is_empty() && line.pending_ms() + ms >= TICK_MS {
                line.blocked = None;
            }
            line.rest(ms);
            self.seen[id] = to;
        }
    }

    fn until_tick<L: AsRef<FluidLink>>(&self, lines: &[L], id: usize) -> u64 {
        TICK_MS.saturating_sub(lines[id].as_ref().line.pending_ms())
    }

    fn sleep<L: AsRef<FluidLink>>(&mut self, lines: &[L], id: usize) {
        if !Self::idle(&lines[id]) {
            let at = self.seen[id] + self.until_tick(lines, id);
            let phase = (at % TICK_MS) as u8;
            self.phases.add(phase);
            self.stuck[id] = Some(phase);
        }
        self.bells[id].sleep();
    }

    fn unstick(&mut self, id: usize) {
        if let Some(phase) = self.stuck[id].take() {
            self.phases.remove(phase);
        }
    }

    fn wait<L: AsRef<FluidLink>>(&mut self, lines: &[L], id: usize) {
        let at = self.seen[id].saturating_add(self.until_tick(lines, id));
        self.due.entry(at).or_default().push(id);
    }

    fn idle<L: AsRef<FluidLink>>(line: &L) -> bool {
        let link = line.as_ref();
        if !link.line.is_empty() {
            return false;
        }
        let src = link.src.read().unwrap_or_else(|e| e.into_inner());
        link.line.is_idle(&src)
    }

    // 授权一变就叫醒全部睡着的线。改锁是玩家操作，不会每步发生。
    fn check_epochs(&mut self) {
        let mut changed = false;
        for (epoch, seen) in &mut self.epochs {
            let now = epoch.now();
            changed |= std::mem::replace(seen, now) != now;
        }
        if changed {
            let asleep = self.bells.iter().enumerate().filter(|(_, b)| b.wake());
            self.woken.extend(asleep.map(|(id, _)| id));
        }
    }
}
