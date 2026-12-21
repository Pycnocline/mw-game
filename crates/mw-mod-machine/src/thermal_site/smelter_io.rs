//! 冶炼炉的物料出入（暂定，待设计）：从入口口取矿、批完成时把热锭放进出料口。
//!
//! 口是普通工场机器（`base:port_item_in`、`base:port_item_out`，没有配方），物品管能接。炉子经
//! 弱句柄读写它们的库存。每批另产炉渣，与热锭一同放进出料口；有流体入口口（`base:port_fluid_in_t1`）
//! 的炉子每放行一批从它的罐里扣冷却液，没有冷却液就不放行（口的细节见 `smelter_ports`）。所有动作都挂在 `PowerClient::deliver` 上，由工厂在每个事件时刻、
//! 排单前调用，所以结果只取决于游戏时间，与帧长无关。
//!
//! 每批货只归属一处：入口口库存（未预留）、`queue`（在制：矿已取出、批已交给炉子）、
//! `held` 与 `held_slag`（成品热锭、炉渣尚未放进出料口）、出料口库存（交付）。出料口按在制批数预留空间，批完成时一定放得下；
//! 出料口或入口口被拆走时，货物留在 `held` 与 `back` 里等口回来，不会消失。
use super::smelter_ports::{Kinds, Ports};
use super::Heater;
use mw_content::shard_items::smelter_balance as bal;
use mw_machine::Furnace;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Weak;

/// 一种可入炉的矿石与对应的热锭，物品编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ore {
    pub ore: u32,
    pub hot: u32,
}

/// 一台冶炼炉的物料状态。没有口的炉子（`ports` 为空）保持旧行为：只计批数，不收发物品。
#[derive(Default)]
pub(super) struct Io {
    pub(super) kinds: Kinds,
    pub(super) ports: Option<Ports>,
    /// 玩家订购、还没交给炉子的批数。
    pub(super) want: u64,
    pub(super) deg: u32,
    /// 在制批次的矿种（`ores` 下标），先进先出，与炉子里的批次一一对应。
    pub(super) queue: VecDeque<u8>,
    /// 已按交付数结算过的批数。
    pub(super) credited: u64,
    /// 要退回入口口的矿石，按矿种下标。
    pub(super) back: BTreeMap<u8, u32>,
    /// 已出炉、还没放进出料口的热锭，按矿种下标。
    pub(super) held: BTreeMap<u8, u32>,
    /// 已出炉、还没放进出料口的炉渣。
    pub(super) held_slag: u32,
    /// 已出炉、还没放进排放口的烟尘。
    pub(super) held_soot: u32,
}

impl Io {
    /// 口齐了没有就是旧行为；有口（哪怕缺一个）就按物料模式。
    pub(super) fn item_mode(&self) -> bool {
        self.ports.is_some()
    }

    /// 没有任何待办货物与订单，推进时不必碰炉子。
    pub(super) fn idle(&self) -> bool {
        self.want == 0
            && self.queue.is_empty()
            && self.back.is_empty()
            && self.held.is_empty()
            && self.held_slag == 0
            && self.held_soot == 0
    }

    /// 物料模式下的订单：批数先记在这里，随矿石到位再交给炉子。目标炉温不得低于配方温度。
    pub(super) fn order(&mut self, batches: u64, deg: u32, min_deg: u32) -> Result<(), String> {
        if deg < min_deg {
            return Err("target below the recipe temperature".into());
        }
        if self.liner_cap().is_some_and(|cap| deg > cap) {
            return Err("target above the liner limit".into());
        }
        self.want = batches;
        self.deg = deg;
        Ok(())
    }

    /// 换了新炉：在制的矿退回入口口，批数记回订单，交付计数从零开始。
    pub(super) fn reset_furnace(&mut self) {
        for k in std::mem::take(&mut self.queue) {
            *self.back.entry(k).or_default() += bal::ORE_PER_BATCH;
            self.want += 1;
        }
        self.credited = 0;
    }

    /// 全部未交付的货物按物品编号折成件数，拆炉或去掉口时交还玩家。
    pub(super) fn leftovers(&mut self) -> Vec<(u32, u32)> {
        let mut out = BTreeMap::<u32, u32>::new();
        let mut add = |item: u32, n: u32| *out.entry(item).or_default() += n;
        for k in std::mem::take(&mut self.queue) {
            add(self.kinds.ores[k as usize].ore, bal::ORE_PER_BATCH);
        }
        for (k, n) in std::mem::take(&mut self.back) {
            add(self.kinds.ores[k as usize].ore, n);
        }
        for (k, n) in std::mem::take(&mut self.held) {
            add(self.kinds.ores[k as usize].hot, n);
        }
        if let Some(slag) = self.kinds.slag {
            add(slag, std::mem::take(&mut self.held_slag));
        }
        if let Some(soot) = self.kinds.soot {
            add(soot, std::mem::take(&mut self.held_soot));
        }
        self.want = 0;
        out.into_iter().filter(|&(_, n)| n > 0).collect()
    }

    /// 在制批数（已取矿、交给炉子），供快照读。
    pub(super) fn loaded(&self) -> u64 {
        self.queue.len() as u64
    }

    /// 排单前的结算：交付的批次出热锭与炉渣、退矿、按库存、冷却液与出料口空间放行新批次。
    /// 同一时刻重复调用不改变任何东西。
    pub(super) fn deliver(&mut self, now: u64, furnace: &mut Furnace, stations: usize) {
        if self.ports.is_none() || self.idle() {
            return;
        }
        // 炉子的状态只在事件时刻前进：先推到 `now`，沿用上一段的供电授权，同一时刻已推过则不动。
        if furnace.capture().anchor < now {
            mw_power::PowerClient::step(furnace, now, &[]);
        }
        let st = furnace.capture();
        let done = st.delivered.saturating_sub(self.credited);
        self.credited = st.delivered;
        for _ in 0..done {
            if let Some(k) = self.queue.pop_front() {
                *self.held.entry(k).or_default() += bal::HOT_PER_BATCH;
                if self.kinds.slag.is_some() {
                    self.held_slag += bal::SLAG_PER_BATCH;
                }
                if self.soot_free().is_some() {
                    self.held_soot += bal::SOOT_PER_BATCH;
                }
            }
        }
        self.flush();
        self.feed_bricks(furnace);
        let free = (stations as u64).saturating_sub(st.runs.len() as u64 + st.left);
        let plan = self.plan(free.min(self.want).min(self.coolant_batches()));
        if plan.is_empty()
            || furnace
                .order(st.left + plan.len() as u64, self.deg_now())
                .is_err()
        {
            return;
        }
        self.take_ore(&plan);
        if let Some(ports) = self.ports.as_ref().filter(|p| p.fluid_at.is_some()) {
            ports.drain_coolant(bal::COOLANT_ML_PER_BATCH * plan.len() as u32);
        }
        self.want -= plan.len() as u64;
        self.queue.extend(plan);
    }

    /// 冷却液够放行几批；没有流体入口口的炉子不要求冷却液，不设上限。
    fn coolant_batches(&self) -> u64 {
        self.ports
            .as_ref()
            .and_then(|p| p.coolant_ml(self.kinds.coolant))
            .map_or(u64::MAX, |ml| u64::from(ml / bal::COOLANT_ML_PER_BATCH))
    }

    /// 有流体入口口、可订批数却没有冷却液，诊断显示 `WaitingFluid`。
    pub(super) fn waiting_fluid(&self) -> bool {
        self.want > 0 && self.coolant_batches() == 0
    }

    /// 把成品放进出料口、退矿放回入口口；放不下或口不在的留着。
    fn flush(&mut self) {
        let Some(ports) = self.ports.clone() else {
            return;
        };
        let ores = self.kinds.ores.clone();
        if let Some(m) = ports.output.as_ref().and_then(Weak::upgrade) {
            let mut m = m.write().unwrap_or_else(|e| e.into_inner());
            for (k, n) in self.held.iter_mut() {
                *n -= m.output.insert(ores[*k as usize].hot, *n);
            }
            if let Some(slag) = self.kinds.slag {
                self.held_slag -= m.output.insert(slag, self.held_slag);
            }
        }
        if let (Some(soot), Some(m)) = (
            self.kinds.soot,
            ports.exhaust.as_ref().and_then(Weak::upgrade),
        ) {
            let mut m = m.write().unwrap_or_else(|e| e.into_inner());
            self.held_soot -= m.output.insert(soot, self.held_soot);
        }
        if let Some(m) = ports.input.as_ref().and_then(Weak::upgrade) {
            let mut m = m.write().unwrap_or_else(|e| e.into_inner());
            for (k, n) in self.back.iter_mut() {
                *n -= m.input.insert(ores[*k as usize].ore, *n);
            }
        }
        self.held.retain(|_, n| *n > 0);
        self.back.retain(|_, n| *n > 0);
    }

    /// 至多 `limit` 批：矿够一批、出料口给在制批与已出炉的热锭、炉渣留得下空间的矿种，按矿种下标先后挑。
    fn plan(&self, limit: u64) -> Vec<u8> {
        let (Some(ports), true) = (&self.ports, limit > 0) else {
            return Vec::new();
        };
        let (Some(input), Some(output)) = (
            ports.input.as_ref().and_then(Weak::upgrade),
            ports.output.as_ref().and_then(Weak::upgrade),
        ) else {
            return Vec::new();
        };
        let (input, output) = (
            input.read().unwrap_or_else(|e| e.into_inner()),
            output.read().unwrap_or_else(|e| e.into_inner()),
        );
        let mut plan: Vec<u8> = Vec::new();
        'batch: while (plan.len() as u64) < limit {
            // 炉渣不分矿种：在制与已选的每一批都要给炉渣留位。
            let batches = (self.queue.len() + plan.len() + 1) as u32;
            let slag_room = self.kinds.slag.is_none_or(|s| {
                output.output.space(s) >= self.held_slag + bal::SLAG_PER_BATCH * batches
            });
            // 有排放口时烟尘也要留位：在制与已选的每一批都占一份。
            let soot_room = self
                .soot_free()
                .is_none_or(|f| f >= self.held_soot + bal::SOOT_PER_BATCH * batches);
            for (k, ore) in self.kinds.ores.iter().enumerate() {
                let k = k as u8;
                let mine = |v: &[u8]| v.iter().filter(|&&x| x == k).count() as u32;
                let queued = self.queue.iter().filter(|&&x| x == k).count() as u32;
                let planned = mine(&plan);
                let ore_ok = input.input.count(ore.ore) >= bal::ORE_PER_BATCH * (planned + 1);
                let held = self.held.get(&k).copied().unwrap_or(0);
                let room = output.output.space(ore.hot)
                    >= held + bal::HOT_PER_BATCH * (queued + planned + 1);
                if ore_ok && room && slag_room && soot_room {
                    plan.push(k);
                    continue 'batch;
                }
            }
            break;
        }
        plan
    }

    fn take_ore(&self, plan: &[u8]) {
        let Some(m) = self
            .ports
            .as_ref()
            .and_then(|p| p.input.as_ref())
            .and_then(Weak::upgrade)
        else {
            return;
        };
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        for &k in plan {
            m.input
                .extract(self.kinds.ores[k as usize].ore, bal::ORE_PER_BATCH);
        }
    }
}

impl Heater {
    /// 炉的订单：物料模式下记在 `Io` 里，否则直接给炉子。
    pub(super) fn order(&mut self, batches: u64, deg: u32) -> Result<(), String> {
        if self.io.item_mode() {
            return self.io.order(batches, deg, self.recipe.temp_deg);
        }
        self.furnace.order(batches, deg).map_err(String::from)
    }
}
