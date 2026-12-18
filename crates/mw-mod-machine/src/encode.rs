//! 加工机器、熔炉与冷却架状态的二进制编码。

use mw_machine::{
    CoolingRackState, FurnaceRecipe, FurnaceSpec, FurnaceState, MachineState, Recipe, SlotState,
};
use mw_runtime::Writer;
use mw_world::BlockPos;

pub(crate) struct SavedMachine {
    pub pos: BlockPos,
    pub tier: u8,
    pub slots: usize,
    pub cap: u32,
    pub state: MachineState,
}

pub(crate) struct SavedFurnace {
    pub pos: BlockPos,
    pub spec: FurnaceSpec,
    pub recipe: FurnaceRecipe,
    pub state: FurnaceState,
}

pub(crate) struct SavedRack {
    pub pos: BlockPos,
    pub slots: usize,
    pub cool_ms: u64,
    pub state: CoolingRackState,
}

fn write_pos(w: &mut Writer, p: BlockPos) {
    w.u32(p.x as u32).u32(p.y as u32).u32(p.z as u32);
}

fn write_pairs(w: &mut Writer, pairs: &[(u32, u32)]) {
    w.u32(pairs.len() as u32);
    for &(item, n) in pairs {
        w.u32(item).u32(n);
    }
}

fn write_recipe(w: &mut Writer, recipe: &Recipe) {
    w.u32(recipe.id).u8(recipe.min_tier);
    write_pairs(w, &recipe.inputs);
    write_pairs(w, &recipe.outputs);
    w.u32(recipe.modes.len() as u32);
    for m in &recipe.modes {
        w.u64(m.duration_ms).u64(m.power);
    }
}

fn write_slots(w: &mut Writer, slots: &[SlotState]) {
    w.u32(slots.len() as u32);
    for s in slots {
        w.u32(s.item).u32(s.count).u32(s.reserved).u32(s.cap);
    }
}

pub(crate) struct EncodedWorld<'a> {
    pub now_ms: u64,
    pub power_supply: u64,
    pub ext: Option<(u64, u64)>,
    pub formed: usize,
    pub tracked: usize,
    pub machines: &'a [SavedMachine],
    pub furnaces: &'a [SavedFurnace],
    pub racks: &'a [SavedRack],
}

pub(crate) fn encode(data: EncodedWorld<'_>) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(data.now_ms).u64(data.power_supply);
    match data.ext {
        Some((avail, granted)) => {
            w.u8(1).u64(avail).u64(granted);
        }
        None => {
            w.u8(0).u64(0).u64(0);
        }
    }
    w.u32(data.formed as u32).u32(data.tracked as u32);
    w.u32(data.machines.len() as u32);
    for m in data.machines {
        write_pos(&mut w, m.pos);
        w.u8(m.tier).u32(m.slots as u32).u32(m.cap);
        write_slots(&mut w, &m.state.input);
        write_slots(&mut w, &m.state.output);
        match &m.state.order {
            Some(o) => {
                w.u8(1);
                write_recipe(&mut w, &o.recipe);
                w.u64(o.remaining).u32(o.mode as u32);
            }
            None => {
                w.u8(0);
            }
        }
        w.u32(m.state.batches.len() as u32);
        for b in &m.state.batches {
            w.u64(b.seq)
                .u32(b.recipe_id)
                .u8(b.min_tier)
                .u64(b.mode.duration_ms)
                .u64(b.mode.power)
                .u64(b.progress_ms);
            write_pairs(&mut w, &b.inputs);
            write_pairs(&mut w, &b.outputs);
        }
        w.u64(m.state.next_seq).u64(m.state.energy_used);
    }
    encode_thermal(&mut w, data.furnaces, data.racks);
    w.finish()
}

fn encode_thermal(w: &mut Writer, furnaces: &[SavedFurnace], racks: &[SavedRack]) {
    w.u32(furnaces.len() as u32);
    for f in furnaces {
        write_pos(w, f.pos);
        w.u64(f.spec.heat_power)
            .u32(f.spec.stations as u32)
            .u64(f.spec.brick_every)
            .u32(f.recipe.temp_deg)
            .u64(f.recipe.duration_ms)
            .u64(f.recipe.power)
            .u64(f.state.target_md)
            .u64(f.state.temp_md)
            .u64(f.state.left)
            .u32(f.state.bricks)
            .u64(f.state.started)
            .u64(f.state.delivered)
            .u64(f.state.anchor)
            .u8(u8::from(f.state.held_heat))
            .u8(u8::from(f.state.held_hold))
            .u64(f.state.energy);
        w.u32(f.state.runs.len() as u32);
        for (idx, r) in f.state.runs.iter().enumerate() {
            let held = f.state.held_runs.get(idx).copied().unwrap_or(false);
            w.u64(r.progress_ms).u64(r.locked_ms).u8(u8::from(held));
        }
    }
    w.u32(racks.len() as u32);
    for r in racks {
        write_pos(w, r.pos);
        w.u32(r.slots as u32)
            .u64(r.cool_ms)
            .u32(r.state.cooled)
            .u64(r.state.now)
            .u32(r.state.left.len() as u32);
        for &left in &r.state.left {
            w.u64(left);
        }
    }
}
