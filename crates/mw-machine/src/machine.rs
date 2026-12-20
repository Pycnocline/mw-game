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
    pub(crate) batches: crate::batches::Batches,
    pub(crate) next_seq: u64,
    pub(crate) energy_used: Energy,
    pub(crate) last_wait: Wait,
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
            batches: Default::default(),
            next_seq: 0,
            energy_used: 0,
            last_wait: Wait::None,
        }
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
            self.batches.general().push(Batch {
                seq: self.next_seq,
                recipe_id: order.recipe.id,
                min_tier: order.recipe.min_tier,
                mode: order.recipe.modes[order.mode],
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
        LoadReq {
            id,
            port: self.port,
            min_tier,
            demand: mode.power,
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

    /// Batches without power keep their progress, materials and reservations.
    pub(crate) fn advance(&mut self, dt_ms: u64, powered: &[bool]) {
        let batches = self.batches.general();
        for (batch, &on) in batches.iter_mut().zip(powered) {
            if on {
                batch.progress_ms += dt_ms;
                self.energy_used += batch.mode.power * dt_ms;
            }
        }
        let output = &mut self.output;
        let (tanks, reserved) = (&self.tanks_out, &mut self.reserved_out);
        batches.retain(|b| {
            let done = b.progress_ms >= b.mode.duration_ms;
            if done {
                for &(item, k) in &b.outputs {
                    output.commit(item, k);
                }
                for (i, &(f, k)) in b.fluid_out.iter().enumerate() {
                    reserved[i] -= k;
                    let _ = tanks[i]
                        .write()
                        .unwrap_or_else(|e| e.into_inner())
                        .fill(f, k);
                }
            }
            !done
        });
    }
}

fn tanks_eq(a: &[Shared<Tank>], b: &[Shared<Tank>]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            std::sync::Arc::ptr_eq(x, y)
                || *x.read().unwrap_or_else(|e| e.into_inner())
                    == *y.read().unwrap_or_else(|e| e.into_inner())
        })
}

impl PartialEq for Machine {
    fn eq(&self, other: &Self) -> bool {
        self.recipe_block == other.recipe_block
            && self.tier == other.tier
            && self.slots == other.slots
            && self.port == other.port
            && self.input == other.input
            && self.output == other.output
            && tanks_eq(&self.tanks_in, &other.tanks_in)
            && tanks_eq(&self.tanks_out, &other.tanks_out)
            && self.reserved_out == other.reserved_out
            && self.gate == other.gate
            && self.order == other.order
            && self.batches == other.batches
            && self.next_seq == other.next_seq
            && self.energy_used == other.energy_used
            && self.last_wait == other.last_wait
    }
}

impl Eq for Machine {}
