use crate::gate::GateRef;
use crate::inventory::Inventory;
use crate::recipe::{FluidId, ItemId, Mode, Recipe};
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_power::{Energy, LoadReq, Port, Wait};

/// Why a machine cannot start another batch right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    NoOrder,
    /// The machine is below the recipe's tier.
    TierTooLow,
    MissingInput(ItemId),
    /// Not enough output room, counting reservations of running batches.
    OutputFull(ItemId),
    SlotsBusy,
    /// The input tank holds too little of the fluid, or another fluid.
    MissingFluid(FluidId),
    /// The output tank lacks room, or holds another fluid.
    FluidFull(FluidId),
    /// Stopped from outside by a switch; contents and batch progress stay as they are.
    Switched,
}

/// A running batch. Its recipe, mode and reserved outputs are fixed at start, so a
/// later change of order or mode never touches it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub seq: u64,
    pub recipe_id: u32,
    pub min_tier: u8,
    pub mode: Mode,
    pub progress_ms: u64,
    pub inputs: Vec<(ItemId, u32)>,
    pub outputs: Vec<(ItemId, u32)>,
    pub fluid_in: Vec<(FluidId, u32)>,
    pub fluid_out: Vec<(FluidId, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) recipe: std::sync::Arc<Recipe>,
    pub(crate) remaining: u64,
    pub(crate) mode: usize,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub(crate) recipe_block: Option<mw_world::BlockId>,
    pub(crate) tier: u8,
    pub(crate) slots: usize,
    pub(crate) port: Port,
    pub input: Inventory,
    pub output: Inventory,
    /// Fluid tanks, matched by position to the recipe's fluid inputs and outputs.
    pub tanks_in: Vec<Shared<Tank>>,
    pub tanks_out: Vec<Shared<Tank>>,
    pub(crate) reserved_out: Vec<u32>,
    pub(crate) gate: Option<GateRef>,
    pub(crate) order: Option<Order>,
    /// Recipe id the player pinned; `None` lets the host pick by stock.
    pub(crate) choice: Option<u32>,
    pub(crate) batches: crate::batches::Batches,
    pub(crate) next_seq: u64,
    pub(crate) energy_used: Energy,
    pub(crate) last_wait: Wait,
    pub(crate) turn: crate::turn::Turn,
    /// 冷启动要多烧的时间（毫秒），0 表示没有升温。由方块种类给定。
    pub(crate) warmup_ms: u64,
    /// 已经付过的升温时间（毫秒），到 `warmup_ms` 就是热态。
    pub(crate) warm_ms: u64,
    /// Set by the host's switch, never saved: the host derives it from its own state.
    pub(crate) paused: bool,
}

impl Machine {
    /// `port.tier` is overwritten with the machine tier.
    pub fn new(
        tier: u8,
        slots: usize,
        mut port: Port,
        input: Inventory,
        output: Inventory,
    ) -> Self {
        port.tier = tier;
        Self {
            recipe_block: None,
            tier,
            slots,
            port,
            input,
            output,
            tanks_in: Vec::new(),
            tanks_out: Vec::new(),
            reserved_out: Vec::new(),
            gate: None,
            order: None,
            choice: None,
            batches: Default::default(),
            next_seq: 0,
            energy_used: 0,
            last_wait: Wait::None,
            turn: Default::default(),
            warmup_ms: 0,
            warm_ms: 0,
            paused: false,
        }
    }

    /// The grid node this machine draws power from.
    pub fn node(&self) -> usize {
        self.port.node
    }

    /// Move the power port to another grid node after the network was rebuilt.
    pub fn set_node(&mut self, node: usize) {
        self.port.node = node;
    }

    /// Replace the order. Running batches keep what they started with.
    pub fn set_order(
        &mut self,
        recipe: Recipe,
        batches: u64,
        mode: usize,
    ) -> Result<(), &'static str> {
        if !recipe.is_valid() || mode >= recipe.modes.len() {
            return Err("recipe needs a mode with positive duration and a valid mode choice");
        }
        self.order = Some(Order {
            recipe: recipe.into(),
            remaining: batches,
            mode,
        });
        Ok(())
    }

    /// Stops new batches. Batches already started still finish.
    pub fn cancel_order(&mut self) {
        self.order = None;
    }

    pub fn remaining_batches(&self) -> u64 {
        self.order.as_ref().map_or(0, |o| o.remaining)
    }

    /// How many new batches could start now, or the reason none can.
    pub fn startable(&self) -> Result<u64, Block> {
        if self.paused {
            return Err(Block::Switched);
        }
        let order = self
            .order
            .as_ref()
            .filter(|o| o.remaining > 0)
            .ok_or(Block::NoOrder)?;
        if order.recipe.min_tier > self.tier {
            return Err(Block::TierTooLow);
        }
        let free = self.slots.saturating_sub(self.batches.len()) as u64;
        if free == 0 {
            return Err(Block::SlotsBusy);
        }
        let mut n = free.min(order.remaining);
        for &(item, k) in &order.recipe.inputs {
            let fit = u64::from(self.input.count(item) / k.max(1));
            if fit == 0 {
                return Err(Block::MissingInput(item));
            }
            n = n.min(fit);
        }
        for &(item, k) in &order.recipe.outputs {
            let fit = u64::from(self.output.space(item) / k.max(1));
            if fit == 0 {
                return Err(Block::OutputFull(item));
            }
            n = n.min(fit);
        }
        n = n.min(self.fluid_limit(&order.recipe)?);
        Ok(n)
    }

    /// The mode a new batch would use, with the recipe's tier floor.
    pub(crate) fn candidate(&self) -> Option<(Mode, u8)> {
        self.order
            .as_ref()
            .map(|o| (o.recipe.modes[o.mode], o.recipe.min_tier))
    }

    /// Start `n` batches, which the caller got from `startable` and power for.
    pub(crate) fn start(&mut self, n: u64) {
        // Out of `self` while batches start, so the fluid side can borrow it.
        let Some(mut order) = self.order.take() else {
            return;
        };
        if self.slots == 1 && n == 1 {
            self.batches.general().reserve_exact(1);
        }
        for _ in 0..n {
            for &(item, k) in &order.recipe.inputs {
                self.input.extract(item, k);
            }
            for &(item, k) in &order.recipe.outputs {
                self.output.reserve(item, k);
            }
            let fluid_out = self.take_fluids(&order.recipe);
            // 冷态的第一批要多花升温的时间，之后保持热态；开工时刻只看游戏时间，与更新频率无关。
            let mut mode = order.recipe.modes[order.mode];
            mode.duration_ms += self.warmup_ms.saturating_sub(self.warm_ms);
            self.warm_ms = self.warm_ms.max(self.warmup_ms);
            self.batches.general().push(Batch {
                seq: self.next_seq,
                recipe_id: order.recipe.id,
                min_tier: order.recipe.min_tier,
                mode,
                progress_ms: 0,
                inputs: order.recipe.inputs.clone(),
                outputs: order.recipe.outputs.clone(),
                fluid_in: order.recipe.fluids.inputs.clone(),
                fluid_out,
            });
            self.next_seq += 1;
            order.remaining -= 1;
        }
        self.order = Some(order);
    }

    /// Everything the machine holds, for when it is broken: stock, output and the
    /// inputs of unfinished batches. No item is lost.
    pub fn dismantle(self) -> Vec<(ItemId, u32)> {
        let mut all: std::collections::BTreeMap<ItemId, u32> = Default::default();
        let held = self.input.items().into_iter().chain(self.output.items());
        let unfinished = self.batches.iter().flat_map(|b| b.inputs.iter().copied());
        for (item, n) in held.chain(unfinished) {
            *all.entry(item).or_default() += n;
        }
        all.into_iter().filter(|&(_, n)| n > 0).collect()
    }

    pub(crate) fn load(&self, id: usize, mode: Mode, min_tier: u8) -> LoadReq {
        // A paused machine asks for a tier no port has, so it is never granted and
        // every scheduling path leaves its batches where they are.
        LoadReq {
            id,
            port: self.port,
            min_tier: if self.paused { u8::MAX } else { min_tier },
            demand: mode.power.max(u64::from(self.paused)),
        }
    }

    /// Next completion and energy-counter headroom of all powered slots together.
    pub(crate) fn event_limits(&self, powered: &[bool]) -> (u64, u64) {
        let mut next = u64::MAX;
        let mut power = 0_u64;
        for (batch, &on) in self.batches.iter().zip(powered) {
            if on {
                next = next.min(batch.mode.duration_ms - batch.progress_ms);
                let Some(total) = power.checked_add(batch.mode.power) else {
                    return (next, 0);
                };
                power = total;
            }
        }
        let safe = (u64::MAX - self.energy_used)
            .checked_div(power)
            .unwrap_or(u64::MAX);
        (next, safe)
    }

    pub(crate) fn progress(&mut self, dt_ms: u64, powered: &[bool]) {
        for (batch, &on) in self.batches.general().iter_mut().zip(powered) {
            if on {
                batch.progress_ms += dt_ms;
                self.energy_used += batch.mode.power * dt_ms;
            }
        }
    }

    pub(crate) fn advance(&mut self, dt_ms: u64, powered: &[bool]) {
        self.progress(dt_ms, powered);
        self.batches.general().retain(|batch| {
            if batch.progress_ms < batch.mode.duration_ms {
                return true;
            }
            for &(item, k) in &batch.outputs {
                self.output.commit(item, k);
            }
            for (i, &(f, k)) in batch.fluid_out.iter().enumerate() {
                self.reserved_out[i] -= k;
                let _ = self.tanks_out[i]
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .fill(f, k);
            }
            false
        });
    }
}
