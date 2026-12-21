//! 流体管线：直接推进 `LinkSet`，与游戏里管道网络用的是同一套休眠与唤醒。
use super::tick::TICK_MS;
use mw_logistics::client::{FluidLink, Shared};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::LinkSet;
use mw_logistics::store::Tank;
use mw_power::PowerClient;
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, RwLock};

/// 采样窗口内流不完、也灌不满的罐容量。
const HUGE: u32 = 2_000_000_000;
/// “多数堵住”场景里，每多少条管线有一条在流动。
const FLOW_EVERY: usize = 100;

fn tank(capacity: u32, amount: u32) -> Shared<Tank> {
    let mut tank = Tank::new(capacity);
    tank.fill(1, amount).unwrap();
    Arc::new(RwLock::new(tank))
}

/// 一组互不相连的管线，各有自己的源罐与目标罐。
pub struct Fluids {
    set: RefCell<LinkSet>,
    now: u64,
}

impl Fluids {
    fn build(n: usize, flows: impl Fn(usize) -> bool) -> Self {
        let lines = (0..n)
            .map(|i| FluidLink {
                line: FluidLine::new(vec![FluidSegment::tier(0); 4]),
                src: tank(HUGE, HUGE),
                dst: tank(if flows(i) { HUGE } else { 0 }, 0),
            })
            .collect();
        Self {
            set: RefCell::new(LinkSet::new(Vec::new(), lines)),
            now: 0,
        }
    }

    /// `n` 条管线全部在流动。
    pub fn flowing(n: usize) -> Self {
        Self::build(n, |_| true)
    }

    /// `n` 条管线里百分之一在流动，其余目标罐已满，应当休眠。
    pub fn mostly_stuck(n: usize) -> Self {
        Self::build(n, |i| i % FLOW_EVERY == 7)
    }

    /// 推进一刻：按宿主的次序交货、求解，再走到下一个事件。
    pub fn step(&mut self) {
        let (set, end) = (self.set.get_mut(), self.now + TICK_MS);
        loop {
            set.deliver(self.now);
            set.step(self.now, &[]);
            if self.now == end {
                break;
            }
            let next = set.next_event_ms(self.now);
            self.now = next.map_or(end, |t| t.min(end));
            set.deliver(self.now);
        }
    }

    /// 全部管线与储罐的状态摘要。
    pub fn digest(&self) -> u64 {
        let mut set = self.set.borrow_mut();
        set.materialize();
        let mut hash = DefaultHasher::new();
        for link in &set.fluids {
            format!("{:?}", link.line.capture()).hash(&mut hash);
            link.src.read().unwrap().contents().hash(&mut hash);
            link.dst.read().unwrap().contents().hash(&mut hash);
        }
        hash.finish()
    }
}
