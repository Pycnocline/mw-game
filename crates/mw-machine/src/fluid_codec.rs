//! Fluid part of a saved machine, appended after the item part. Older saves end
//! before it and read back with empty tanks.

use crate::machine::Batch;
use crate::recipe::FluidId;
use crate::state::{MachineState, OrderState};
use mw_save::{Reader, Writer};

pub(crate) fn put_fluids(w: &mut Writer, v: &[(FluidId, u32)]) {
    w.u32(v.len() as u32);
    for &(f, ml) in v {
        w.u32(f).u32(ml);
    }
}

fn get_fluids(r: &mut Reader) -> Result<Vec<(FluidId, u32)>, String> {
    (0..r.u32()?).map(|_| Ok((r.u32()?, r.u32()?))).collect()
}

fn put_tanks(w: &mut Writer, v: &[Option<(FluidId, u32)>]) {
    w.u32(v.len() as u32);
    for t in v {
        match t {
            None => w.u8(0),
            Some((f, ml)) => w.u8(1).u32(*f).u32(*ml),
        };
    }
}

fn get_tanks(r: &mut Reader) -> Result<Vec<Option<(FluidId, u32)>>, String> {
    let mut out = Vec::new();
    for _ in 0..r.u32()? {
        out.push(if r.u8()? == 1 {
            Some((r.u32()?, r.u32()?))
        } else {
            None
        });
    }
    Ok(out)
}

/// Tank contents, tank positions and output room held for running batches.
pub(crate) type Tail = (
    Vec<Option<(FluidId, u32)>>,
    Vec<Option<(FluidId, u32)>>,
    Vec<u32>,
);

pub(crate) fn put_section(w: &mut Writer, s: &MachineState) {
    if let Some(o) = &s.order {
        put_fluids(w, &o.recipe.fluids.inputs);
        put_fluids(w, &o.recipe.fluids.outputs);
        w.u8(u8::from(o.recipe.fluids.source));
    }
    for b in &s.batches {
        put_fluids(w, &b.fluid_in);
        put_fluids(w, &b.fluid_out);
    }
    put_tanks(w, &s.tanks_in);
    put_tanks(w, &s.tanks_out);
    w.u32(s.reserved_out.len() as u32);
    for &n in &s.reserved_out {
        w.u32(n);
    }
}

pub(crate) fn get_section(
    r: &mut Reader,
    order: &mut Option<OrderState>,
    batches: &mut [Batch],
) -> Result<Tail, String> {
    if r.is_empty() {
        return Ok(Default::default());
    }
    if let Some(o) = order.as_mut() {
        o.recipe.fluids.inputs = get_fluids(r)?;
        o.recipe.fluids.outputs = get_fluids(r)?;
        o.recipe.fluids.source = r.u8()? == 1;
    }
    for b in batches.iter_mut() {
        b.fluid_in = get_fluids(r)?;
        b.fluid_out = get_fluids(r)?;
    }
    let tanks_in = get_tanks(r)?;
    let tanks_out = get_tanks(r)?;
    let reserved = (0..r.u32()?).map(|_| r.u32()).collect::<Result<_, _>>()?;
    Ok((tanks_in, tanks_out, reserved))
}
