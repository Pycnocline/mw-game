//! 冶炼炉的物料出入（暂定，待设计）：从入口口取矿、批完成时把热锭放进出料口。
//!
//! 口是普通工场机器（`base:port_item_in`、`base:port_item_out`，没有配方），物品管能接。炉子经
//! 弱句柄读写它们的库存。所有动作都挂在 `PowerClient::deliver` 上，由工厂在每个事件时刻、
//! 排单前调用，所以结果只取决于游戏时间，与帧长无关。
//!
//! 每批货只归属一处：入口口库存（未预留）、`queue`（在制：矿已取出、批已交给炉子）、
//! `held`（成品热锭尚未放进出料口）、出料口库存（交付）。出料口按在制批数预留空间，批完成时一定放得下；
//! 出料口或入口口被拆走时，货物留在 `held` 与 `back` 里等口回来，不会消失。
use super::Heater;
use mw_content::shard_items::smelter_balance as bal;
use mw_machine::{Factory, Furnace, Machine};
use mw_world::BlockPos;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, RwLock, Weak};

/// 一种可入炉的矿石与对应的热锭，物品编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ore {
    pub ore: u32,
    pub hot: u32,
}

/// 入口口与出料口机器的弱句柄；口被拆走后句柄失效，读写都当作没有。
#[derive(Clone, Default)]
pub(super) struct Ports {
    /// 口方块的位置；机器晚于结构出现（读档、区块加载）时据此补接句柄。
    pub input_at: Option<BlockPos>,
    pub output_at: Option<BlockPos>,
    pub input: Option<Weak<RwLock<Machine>>>,
    pub output: Option<Weak<RwLock<Machine>>>,
}

impl Ports {
    /// 句柄没接上或机器已被换掉的，按位置重新接。
    pub(super) fn relink(&mut self, factory: &Factory) {
        let fix = |at: Option<BlockPos>, h: &mut Option<Weak<RwLock<Machine>>>| {
            if h.as_ref().is_some_and(|w| w.strong_count() > 0) {
                return;
            }
            *h = at.and_then(|p| {
                let id = factory.machines.machine_at(p)?;
                factory.plant.machine_handle(id)
            });
        };
        fix(self.input_at, &mut self.input);
        fix(self.output_at, &mut self.output);
    }
}

/// 一台冶炼炉的物料状态。没有口的炉子（`ports` 为空）保持旧行为：只计批数，不收发物品。
#[derive(Default)]
pub(super) struct Io {
    pub(super) ores: Arc<[Ore]>,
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
}

impl Io {
    /// 口齐了没有就是旧行为；有口（哪怕缺一个）就按物料模式。
    pub(super) fn item_mode(&self) -> bool {
        self.ports.is_some()
    }

    /// 没有任何待办货物与订单，推进时不必碰炉子。
    pub(super) fn idle(&self) -> bool {
        self.want == 0 && self.queue.is_empty() && self.back.is_empty() && self.held.is_empty()
    }

    /// 物料模式下的订单：批数先记在这里，随矿石到位再交给炉子。目标炉温不得低于配方温度。
    pub(super) fn order(&mut self, batches: u64, deg: u32, min_deg: u32) -> Result<(), String> {
        if deg < min_deg {
            return Err("target below the recipe temperature".into());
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
            add(self.ores[k as usize].ore, bal::ORE_PER_BATCH);
        }
        for (k, n) in std::mem::take(&mut self.back) {
            add(self.ores[k as usize].ore, n);
        }
        for (k, n) in std::mem::take(&mut self.held) {
            add(self.ores[k as usize].hot, n);
        }
        self.want = 0;
        out.into_iter().filter(|&(_, n)| n > 0).collect()
    }

    /// 在制批数（已取矿、交给炉子），供快照读。
    pub(super) fn loaded(&self) -> u64 {
        self.queue.len() as u64
    }

    /// 排单前的结算：交付的批次出热锭、退矿、按库存与出料口空间放行新批次。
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
            }
        }
        self.flush();
        let free = (stations as u64).saturating_sub(st.runs.len() as u64 + st.left);
        let plan = self.plan(free.min(self.want));
        if plan.is_empty()
            || furnace
                .order(st.left + plan.len() as u64, self.deg)
                .is_err()
        {
            return;
        }
        self.take_ore(&plan);
        self.want -= plan.len() as u64;
        self.queue.extend(plan);
    }

    /// 把成品放进出料口、退矿放回入口口；放不下或口不在的留着。
    fn flush(&mut self) {
        let Some(ports) = self.ports.clone() else {
            return;
        };
        let ores = self.ores.clone();
        if let Some(m) = ports.output.as_ref().and_then(Weak::upgrade) {
            let mut m = m.write().unwrap_or_else(|e| e.into_inner());
            for (k, n) in self.held.iter_mut() {
                *n -= m.output.insert(ores[*k as usize].hot, *n);
            }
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

    /// 至多 `limit` 批：矿够一批、出料口给在制批与已出炉热锭留得下空间的矿种，按矿种下标先后挑。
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
            for (k, ore) in self.ores.iter().enumerate() {
                let k = k as u8;
                let mine = |v: &[u8]| v.iter().filter(|&&x| x == k).count() as u32;
                let queued = self.queue.iter().filter(|&&x| x == k).count() as u32;
                let planned = mine(&plan);
                let ore_ok = input.input.count(ore.ore) >= bal::ORE_PER_BATCH * (planned + 1);
                let held = self.held.get(&k).copied().unwrap_or(0);
                let room = output.output.space(ore.hot)
                    >= held + bal::HOT_PER_BATCH * (queued + planned + 1);
                if ore_ok && room {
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
                .extract(self.ores[k as usize].ore, bal::ORE_PER_BATCH);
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
