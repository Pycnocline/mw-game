//! Saving machines and power blocks through `mw-save`'s [`Persist`] interface.
//!
//! The factory is rebuilt from the world as chunks load, so saved state cannot be
//! put on machines that do not exist yet. [`MachinesSave::load_state`] parks it by
//! block position; a machine created at that position picks it up. Parked state
//! for chunks that never load again is written back unchanged at the next save.

use crate::factory::Factory;
use crate::fluid_codec;
use crate::machine::Batch;
use crate::recipe::{ItemId, Mode, Recipe};
use crate::state::{ItemNames, MachineState, OrderState, SlotState};
use mw_save::{decode_entries, encode_entries, Persist, Reader, Writer};
use mw_world::BlockPos;

const VERSION: u8 = 1;

/// Domain for machine inventories, orders and running batches.
pub const MACHINES_DOMAIN: &str = "machines";
/// Domain for generator fuel and storage charge.
pub const POWER_DOMAIN: &str = "power-blocks";

fn put_items(w: &mut Writer, names: &dyn ItemNames, items: &[(ItemId, u32)]) {
    let known: Vec<_> = items
        .iter()
        .filter_map(|&(i, n)| names.name(i).map(|s| (s, n)))
        .collect();
    w.u32(known.len() as u32);
    for (name, n) in known {
        w.str(&name).u32(n);
    }
}

fn get_items(r: &mut Reader, names: &dyn ItemNames) -> Result<Vec<(ItemId, u32)>, String> {
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let (name, n) = (r.str()?, r.u32()?);
        if let Some(id) = names.id(name) {
            out.push((id, n));
        }
    }
    Ok(out)
}

fn put_slots(w: &mut Writer, names: &dyn ItemNames, slots: &[SlotState]) {
    let known: Vec<_> = slots
        .iter()
        .filter_map(|s| names.name(s.item).map(|n| (n, s)))
        .collect();
    w.u32(known.len() as u32);
    for (name, s) in known {
        w.str(&name).u32(s.count).u32(s.reserved).u32(s.cap);
    }
}

fn get_slots(r: &mut Reader, names: &dyn ItemNames) -> Result<Vec<SlotState>, String> {
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        let name = r.str()?;
        let (count, reserved, cap) = (r.u32()?, r.u32()?, r.u32()?);
        if let Some(item) = names.id(name) {
            out.push(SlotState {
                item,
                count,
                reserved,
                cap,
            });
        }
    }
    Ok(out)
}

fn put_mode(w: &mut Writer, m: Mode) {
    w.u64(m.duration_ms).u64(m.power);
}

fn get_mode(r: &mut Reader) -> Result<Mode, String> {
    Ok(Mode {
        duration_ms: r.u64()?,
        power: r.u64()?,
    })
}

fn encode_machine(s: &MachineState, names: &dyn ItemNames) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(VERSION);
    put_slots(&mut w, names, &s.input);
    put_slots(&mut w, names, &s.output);
    match &s.order {
        None => {
            w.u8(0);
        }
        Some(o) => {
            w.u8(1).u32(o.recipe.id).u8(o.recipe.min_tier);
            put_items(&mut w, names, &o.recipe.inputs);
            put_items(&mut w, names, &o.recipe.outputs);
            w.u32(o.recipe.modes.len() as u32);
            for m in &o.recipe.modes {
                put_mode(&mut w, *m);
            }
            w.u64(o.remaining).u32(o.mode as u32);
        }
    }
    w.u32(s.batches.len() as u32);
    for b in &s.batches {
        w.u64(b.seq)
            .u32(b.recipe_id)
            .u8(b.min_tier)
            .u64(b.progress_ms);
        put_mode(&mut w, b.mode);
        put_items(&mut w, names, &b.inputs);
        put_items(&mut w, names, &b.outputs);
    }
    w.u64(s.next_seq).u64(s.energy_used);
    fluid_codec::put_section(&mut w, s);
    // Only written when pinned, so saves of unpinned machines stay readable by older builds.
    if let Some(id) = s.choice {
        w.u8(1).u32(id);
    }
    // 升温状态只在非零时写，标记 2；放在选择之后。
    if s.warm_ms > 0 {
        w.u8(2).u64(s.warm_ms);
    }
    w.finish()
}

fn decode_machine(bytes: &[u8], names: &dyn ItemNames) -> Result<MachineState, String> {
    let mut r = Reader::new(bytes);
    if r.u8()? != VERSION {
        return Err("机器状态版本不认识".into());
    }
    let input = get_slots(&mut r, names)?;
    let output = get_slots(&mut r, names)?;
    let order = if r.u8()? == 1 {
        let (id, min_tier) = (r.u32()?, r.u8()?);
        let inputs = get_items(&mut r, names)?;
        let outputs = get_items(&mut r, names)?;
        let modes = (0..r.u32()?)
            .map(|_| get_mode(&mut r))
            .collect::<Result<Vec<_>, _>>()?;
        Some(OrderState {
            recipe: Recipe {
                id,
                min_tier,
                inputs,
                outputs,
                fluids: Default::default(),
                modes,
            },
            remaining: r.u64()?,
            mode: r.u32()? as usize,
        })
    } else {
        None
    };
    let mut batches = Vec::new();
    for _ in 0..r.u32()? {
        let (seq, recipe_id, min_tier, progress_ms) = (r.u64()?, r.u32()?, r.u8()?, r.u64()?);
        let mode = get_mode(&mut r)?;
        batches.push(Batch {
            seq,
            recipe_id,
            min_tier,
            mode,
            progress_ms,
            inputs: get_items(&mut r, names)?,
            outputs: get_items(&mut r, names)?,
            fluid_in: vec![],
            fluid_out: vec![],
        });
    }
    let (next_seq, energy_used) = (r.u64()?, r.u64()?);
    let mut order = order;
    let tail = fluid_codec::get_section(&mut r, &mut order, &mut batches)?;
    let mut choice = None;
    let mut warm_ms = 0;
    while !r.is_empty() {
        match r.u8()? {
            1 => choice = Some(r.u32()?),
            2 => warm_ms = r.u64()?,
            _ => return Err("机器配方选择标记非法".into()),
        }
    }
    if !r.is_empty() {
        return Err("机器状态末尾有多余字节".into());
    }
    Ok(MachineState {
        input,
        output,
        order,
        choice,
        batches,
        next_seq,
        energy_used,
        warm_ms,
        tanks_in: tail.0,
        tanks_out: tail.1,
        reserved_out: tail.2,
    })
}

/// Saves every machine in a factory, by block position.
pub struct MachinesSave<'a> {
    pub factory: &'a mut Factory,
    pub names: &'a dyn ItemNames,
}

impl Persist for MachinesSave<'_> {
    fn domain(&self) -> &'static str {
        MACHINES_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let f = &*self.factory;
        let mut entries: Vec<(BlockPos, Vec<u8>)> = f
            .machines
            .positions()
            .into_iter()
            .filter_map(|pos| {
                let id = f.machines.machine_at(pos)?;
                let state = f.plant.machine_state(id);
                Some((pos, encode_machine(&state, self.names)))
            })
            .collect();
        entries.extend(
            f.machines
                .parked()
                .map(|(p, s)| (*p, encode_machine(s, self.names))),
        );
        encode_entries(&entries)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut parked = Vec::new();
        for (pos, data) in decode_entries(bytes)? {
            parked.push((pos, decode_machine(&data, self.names)?));
        }
        for (pos, state) in parked {
            match self.factory.machines.machine_at(pos) {
                Some(id) => self.factory.plant.machine_mut(id).restore(state),
                None => self.factory.machines.park(pos, state),
            }
        }
        Ok(())
    }
}

/// Saves generator fuel and storage charge, by block position.
pub struct PowerSave<'a> {
    pub factory: &'a mut Factory,
}

impl Persist for PowerSave<'_> {
    fn domain(&self) -> &'static str {
        POWER_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let f = &*self.factory;
        let mut entries: Vec<(BlockPos, Vec<u8>)> = f
            .power
            .energy_levels(f.plant.grid())
            .into_iter()
            .map(|(p, e)| (p, Writer::new().u8(VERSION).u64(e).finish()))
            .collect();
        entries.extend(
            f.power
                .parked()
                .map(|(p, e)| (*p, Writer::new().u8(VERSION).u64(*e).finish())),
        );
        encode_entries(&entries)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut parked = Vec::new();
        for (pos, data) in decode_entries(bytes)? {
            let mut r = Reader::new(&data);
            if r.u8()? != VERSION {
                return Err("电力方块状态版本不认识".into());
            }
            parked.push((pos, r.u64()?));
        }
        // Blocks already in the factory keep their live level; the world just
        // loaded them, so the saved one is parked for the next block at that spot.
        for (pos, energy) in parked {
            self.factory.power.park(pos, energy);
        }
        Ok(())
    }
}
