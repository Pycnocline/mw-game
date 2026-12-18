//! 恒星熔炉的舱与整体推进（终局 02）。
//!
//! 一个核心带动多个舱。每个舱有一张订单：总批数、配方温度与常规批时长。并行上限随燃烧档，
//! 在制批次保持开工时的时长；换档后空出的工位在同一刻补批。

use crate::star_core::{Core, Perks};

/// 舱类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bay {
    /// 熔炼舱：并行 4 × k。
    Smelt,
    /// 熔融舱：并行 2 × k，直接产出熔融金属。
    Melt,
    /// 等离子舱：燃烧档 3 以上才能工作，并行 k。
    Plasma,
}

impl Bay {
    pub fn parallel(self, k: u8, perks: &Perks) -> u32 {
        let k = k as u32;
        match self {
            Bay::Smelt => 4 * k + if perks.smelt_parallel_k { k } else { 0 },
            Bay::Melt => 2 * k + if perks.melt_parallel_k { k } else { 0 },
            Bay::Plasma => k + perks.plasma_parallel,
        }
    }
}

/// 订单里的配方参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// 要求核温，度。
    pub temp: u32,
    /// 常规批时长，毫秒。
    pub time_ms: u32,
}

/// 订单不能开新批的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// 核心没点着。
    Unlit,
    /// 等离子舱需要的最低燃烧档。
    NeedLevel(u8),
    /// 核温低于配方温度，差几度。
    Cold { short_deg: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub recipe: Recipe,
    /// 还没开工的批数。
    pub waiting: u32,
    /// 在制批次的剩余毫秒。
    pub running: Vec<u32>,
    pub done: u32,
}

#[derive(Clone, Debug)]
pub struct Chamber {
    pub bay: Bay,
    pub order: Option<Order>,
}

/// 核心加若干舱。
pub struct Forge {
    pub core: Core,
    pub perks: Perks,
    pub chambers: Vec<Chamber>,
}

impl Forge {
    pub fn new(bays: &[Bay]) -> Self {
        Self {
            core: Core::new(),
            perks: Perks::default(),
            chambers: bays
                .iter()
                .map(|&bay| Chamber { bay, order: None })
                .collect(),
        }
    }

    /// 下订单。已有订单未完成时返回 `false`。随后立刻补批。
    pub fn order(&mut self, chamber: usize, batches: u32, recipe: Recipe) -> bool {
        let c = &mut self.chambers[chamber];
        if c.order
            .as_ref()
            .is_some_and(|o| o.waiting + o.running.len() as u32 > 0)
        {
            return false;
        }
        c.order = Some(Order {
            recipe,
            waiting: batches,
            running: Vec::new(),
            done: 0,
        });
        self.fill();
        true
    }

    /// 订单当前不能开新批的原因，能开则为 `None`。
    pub fn blocked(&self, chamber: usize) -> Option<Blocked> {
        let c = &self.chambers[chamber];
        let o = c.order.as_ref()?;
        if !self.core.lit() {
            return Some(Blocked::Unlit);
        }
        if c.bay == Bay::Plasma && self.core.level() < 3 {
            return Some(Blocked::NeedLevel(3));
        }
        let t = self.core.temp(&self.perks);
        (t < o.recipe.temp).then(|| Blocked::Cold {
            short_deg: o.recipe.temp - t,
        })
    }

    /// 在并行上限内补批，批时长在此刻锁定。
    pub fn fill(&mut self) {
        for i in 0..self.chambers.len() {
            if self.chambers[i].order.is_none() || self.blocked(i).is_some() {
                continue;
            }
            let cap = self.chambers[i]
                .bay
                .parallel(self.core.level(), &self.perks) as usize;
            let cut = self.perks.cycle_cut_pct.min(90);
            let o = self.chambers[i].order.as_mut().unwrap();
            let ms = (o.recipe.time_ms as u64 * (100 - cut as u64) / 100) as u32;
            while o.waiting > 0 && o.running.len() < cap {
                o.waiting -= 1;
                o.running.push(ms);
            }
        }
    }

    /// 推进 `dt_ms` 毫秒：烧燃料、走批次、完工后补批。燃料耗尽熄火后所有批次停住。
    pub fn advance(&mut self, mut dt_ms: u32) {
        self.fill();
        while dt_ms > 0 {
            let next = self
                .chambers
                .iter()
                .filter_map(|c| c.order.as_ref())
                .flat_map(|o| o.running.iter().copied())
                .min();
            let step = next.map_or(dt_ms, |n| n.min(dt_ms));
            let used = self.core.burn(step, &self.perks);
            if !self.core.lit() && used < step {
                self.progress(used);
                return;
            }
            self.progress(step);
            dt_ms -= step;
            self.fill();
        }
    }

    fn progress(&mut self, ms: u32) {
        let mut finished = 0u64;
        for o in self.chambers.iter_mut().filter_map(|c| c.order.as_mut()) {
            for r in o.running.iter_mut() {
                *r -= ms;
            }
            let before = o.running.len();
            o.running.retain(|&r| r > 0);
            let n = before - o.running.len();
            o.done += n as u32;
            finished += n as u64;
        }
        self.core.count_batches(finished);
    }
}
