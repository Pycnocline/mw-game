//! Saved machine state: what a machine holds and is doing, as plain data.
//!
//! Items appear by id here. The encoding in [`crate::persist`] turns ids into names
//! through [`ItemNames`], so a save survives a changed item table.

use crate::machine::{Batch, Machine, Order};
use crate::recipe::{FluidId, ItemId, Recipe};
use mw_power::Wait;

/// Item ids to stable names and back. The item registry's owner implements it.
pub trait ItemNames {
    fn name(&self, id: ItemId) -> Option<String>;
    fn id(&self, name: &str) -> Option<ItemId>;
}

/// One inventory slot: stock, room held for running batches, and its cap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotState {
    pub item: ItemId,
    pub count: u32,
    pub reserved: u32,
    pub cap: u32,
}

/// The standing order: the whole recipe is kept, so it still means the same
/// thing after the recipe tables change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderState {
    pub recipe: Recipe,
    pub remaining: u64,
    pub mode: usize,
}

/// Everything about a machine that is not fixed by its block kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineState {
    pub input: Vec<SlotState>,
    pub output: Vec<SlotState>,
    pub order: Option<OrderState>,
    /// Recipe id the player pinned for this machine, if any.
    pub choice: Option<u32>,
    /// 各面进出设置的打包值，0 表示全通。
    pub faces: u16,
    pub batches: Vec<Batch>,
    pub next_seq: u64,
    pub energy_used: u64,
    /// 已付过的升温毫秒数（整数毫秒）。
    pub warm_ms: u64,
    /// 升温/降温余出的半毫秒位，配合 `warm_ms` 精确还原热度。
    pub warm_odd: bool,
    /// 受控阀门的手动开启状态（默认关闭）。
    pub valve_open: bool,
    /// Fluid tank contents, by tank position.
    pub tanks_in: Vec<Option<(FluidId, u32)>>,
    pub tanks_out: Vec<Option<(FluidId, u32)>>,
    /// Output room held for running batches, by output tank.
    pub reserved_out: Vec<u32>,
    /// 供电档位与排队时刻。
    pub turn: crate::turn::Turn,
}

fn slots(inv: &crate::inventory::Inventory) -> Vec<SlotState> {
    inv.raw_slots()
        .into_iter()
        .map(|(item, count, reserved, cap)| SlotState {
            item,
            count,
            reserved,
            cap,
        })
        .collect()
}

impl Machine {
    /// The recipe id the player pinned, or `None` when the host picks by stock.
    pub fn recipe_choice(&self) -> Option<u32> {
        self.choice
    }

    /// Pin a recipe (or `None` for automatic) and drop the standing order, so the
    /// next one follows the choice. Batches already running keep their recipe.
    pub fn set_recipe_choice(&mut self, choice: Option<u32>) {
        if self.choice != choice {
            self.choice = choice;
            self.order = None;
        }
    }

    /// Copy out the state worth saving.
    pub fn capture(&self) -> MachineState {
        self.save_parts(&self.input, &self.output, self.batches.clone().into_vec())
    }

    // A private window can supply adjusted stocks and batches. Borrow its
    // immutable recipe directly, without contending on a shared reference count.
    pub(crate) fn save_parts(
        &self,
        input: &crate::Inventory,
        output: &crate::Inventory,
        batches: Vec<Batch>,
    ) -> MachineState {
        MachineState {
            input: slots(input),
            output: slots(output),
            order: self.order.as_ref().map(|o| OrderState {
                recipe: (*o.recipe).clone(),
                remaining: o.remaining,
                mode: o.mode,
            }),
            choice: self.choice,
            faces: self.faces,
            batches,
            next_seq: self.next_seq,
            energy_used: self.energy_used,
            warm_ms: self.warm_half_ms / crate::machine_heat::HEAT_UP_HALF_PER_MS,
            warm_odd: self.warm_half_ms & 1 != 0,
            valve_open: self.valve_open,
            tanks_in: self
                .tanks_in
                .iter()
                .map(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
                .collect(),
            tanks_out: self
                .tanks_out
                .iter()
                .map(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
                .collect(),
            reserved_out: self.reserved_out.clone(),
            turn: self.turn,
        }
    }

    /// Put saved state back. Slots, batches and order replace the current ones;
    /// the block kind (tier, slots, port) stays as the world gave it. A running
    /// batch beyond this machine's slot count is kept, it just finishes first.
    pub fn restore(&mut self, s: MachineState) {
        for (inv, saved) in [(&mut self.input, s.input), (&mut self.output, s.output)] {
            for slot in saved {
                inv.restore_slot(slot.item, slot.count, slot.reserved, slot.cap);
            }
        }
        self.order = s
            .order
            .filter(|o| o.recipe.is_valid() && o.mode < o.recipe.modes.len())
            .map(|o| Order {
                recipe: o.recipe.into(),
                remaining: o.remaining,
                mode: o.mode,
            });
        self.choice = s.choice;
        self.faces = s.faces;
        self.batches = crate::batches::Batches::General(s.batches);
        self.next_seq = s.next_seq;
        self.energy_used = s.energy_used;
        self.warm_half_ms = s
            .warm_ms
            .saturating_mul(crate::machine_heat::HEAT_UP_HALF_PER_MS)
            .saturating_add(u64::from(s.warm_odd));
        self.valve_open = s.valve_open;
        self.turn = s.turn;
        // Tanks keep the capacity the block kind gave them; contents are refilled.
        for (tank, saved) in self.tanks_in.iter().zip(s.tanks_in) {
            if let Some((f, ml)) = saved {
                let _ = tank.write().unwrap_or_else(|e| e.into_inner()).fill(f, ml);
            }
        }
        for (tank, saved) in self.tanks_out.iter().zip(s.tanks_out) {
            if let Some((f, ml)) = saved {
                let _ = tank.write().unwrap_or_else(|e| e.into_inner()).fill(f, ml);
            }
        }
        for (slot, saved) in self.reserved_out.iter_mut().zip(s.reserved_out) {
            *slot = saved;
        }
        self.last_wait = Wait::None;
    }
}
