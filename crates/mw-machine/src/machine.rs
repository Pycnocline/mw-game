use crate::inventory::Inventory;
use crate::recipe::{FluidId, ItemId, Mode, Recipe};
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_power::{Energy, LoadReq, Port, Wait};
use std::cell::RefCell;
use std::rc::Rc;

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
    pub(crate) inputs: Vec<(ItemId, u32)>,
    pub(crate) outputs: Vec<(ItemId, u32)>,
    pub(crate) fluid_in: Vec<(FluidId, u32)>,
    pub(crate) fluid_out: Vec<(FluidId, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) recipe: Recipe,
    pub(crate) remaining: u64,
    pub(crate) mode: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    pub(crate) tier: u8,
    pub(crate) slots: usize,
    pub(crate) port: Port,
    pub input: Inventory,
    pub output: Inventory,
    /// Fluid tanks, matched by position to the recipe's fluid inputs and outputs.
    pub tanks_in: Vec<Shared<Tank>>,
    pub tanks_out: Vec<Shared<Tank>>,
    pub(crate) reserved_out: Vec<u32>,
    pub(crate) order: Option<Order>,
    pub(crate) batches: Vec<Batch>,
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
            tier,
            slots,
            port,
            input,
            output,
            tanks_in: Vec::new(),
            tanks_out: Vec::new(),
            reserved_out: Vec::new(),
            order: None,
            batches: Vec::new(),
            next_seq: 0,
            energy_used: 0,
            last_wait: Wait::None,
        }
    }

    /// Give the machine fluid tanks (ml). Empty tanks only; call once after `new`.
    pub fn with_tanks(mut self, inputs: &[u32], outputs: &[u32]) -> Self {
        self.tanks_in = inputs
            .iter()
            .map(|&c| Rc::new(RefCell::new(Tank::new(c))))
            .collect();
        self.tanks_out = outputs
            .iter()
            .map(|&c| Rc::new(RefCell::new(Tank::new(c))))
            .collect();
        self.reserved_out = vec![0; outputs.len()];
        self
    }

    /// Fluids held now, for the caller to hand back when the machine is broken.
    pub fn fluids(&self) -> Vec<(FluidId, u32)> {
        let held = self.tanks_in.iter().chain(&self.tanks_out);
        let running = self.batches.iter().flat_map(|b| b.fluid_in.iter().copied());
        held.filter_map(|t| t.borrow().contents())
            .chain(running)
            .collect()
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
            recipe,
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
        for (i, &(f, k)) in order.recipe.fluids.inputs.iter().enumerate() {
            let have = match self.tanks_in.get(i).and_then(|t| t.borrow().contents()) {
                Some((tf, a)) if tf == f => a,
                _ => 0,
            };
            let fit = u64::from(have / k.max(1));
            if fit == 0 {
                return Err(Block::MissingFluid(f));
            }
            n = n.min(fit);
        }
        for (i, &(f, k)) in order.recipe.fluids.outputs.iter().enumerate() {
            let Some(tank) = self.tanks_out.get(i) else {
                return Err(Block::FluidFull(f));
            };
            let tank = tank.borrow();
            if tank.contents().is_some_and(|(tf, _)| tf != f) {
                return Err(Block::FluidFull(f));
            }
            let room = tank.space().saturating_sub(self.reserved_out[i]);
            let fit = u64::from(room / k.max(1));
            if fit == 0 {
                return Err(Block::FluidFull(f));
            }
            n = n.min(fit);
        }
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
        let Some(order) = self.order.as_mut() else {
            return;
        };
        for _ in 0..n {
            for &(item, k) in &order.recipe.inputs {
                self.input.extract(item, k);
            }
            for &(item, k) in &order.recipe.outputs {
                self.output.reserve(item, k);
            }
            for (i, &(_, k)) in order.recipe.fluids.inputs.iter().enumerate() {
                self.tanks_in[i].borrow_mut().drain(k);
            }
            for (i, &(_, k)) in order.recipe.fluids.outputs.iter().enumerate() {
                self.reserved_out[i] += k;
            }
            self.batches.push(Batch {
                seq: self.next_seq,
                recipe_id: order.recipe.id,
                min_tier: order.recipe.min_tier,
                mode: order.recipe.modes[order.mode],
                progress_ms: 0,
                inputs: order.recipe.inputs.clone(),
                outputs: order.recipe.outputs.clone(),
                fluid_in: order.recipe.fluids.inputs.clone(),
                fluid_out: order.recipe.fluids.outputs.clone(),
            });
            self.next_seq += 1;
            order.remaining -= 1;
        }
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

    /// Time until the next running batch completes, given which ones have power.
    pub(crate) fn next_event_ms(&self, powered: &[bool]) -> Option<u64> {
        let running = self.batches.iter().zip(powered).filter(|(_, p)| **p);
        running
            .map(|(b, _)| b.mode.duration_ms - b.progress_ms)
            .min()
    }

    /// Batches without power keep their progress, materials and reservations.
    pub(crate) fn advance(&mut self, dt_ms: u64, powered: &[bool]) {
        for (batch, &on) in self.batches.iter_mut().zip(powered) {
            if on {
                batch.progress_ms += dt_ms;
                self.energy_used += batch.mode.power * dt_ms;
            }
        }
        let output = &mut self.output;
        let (tanks, reserved) = (&self.tanks_out, &mut self.reserved_out);
        self.batches.retain(|b| {
            let done = b.progress_ms >= b.mode.duration_ms;
            if done {
                for &(item, k) in &b.outputs {
                    output.commit(item, k);
                }
                for (i, &(f, k)) in b.fluid_out.iter().enumerate() {
                    reserved[i] -= k;
                    let _ = tanks[i].borrow_mut().fill(f, k);
                }
            }
            !done
        });
    }
}
