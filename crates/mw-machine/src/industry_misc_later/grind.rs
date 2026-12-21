//! The hand grindstone, the scrubber and depleted rods.

use crate::industry_materials_1::Form;

/// What goes into the grindstone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// An ore piece worth this many quarter-shares.
    Ore(u32),
    /// A piece in a processed form.
    Form(Form),
}

/// What one click gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    /// Powder, 4 quarter-shares each.
    pub powder: u32,
    /// Fines, 1 quarter-share each: the loss comes back as fines.
    pub fines: u32,
}

/// One right click on the grindstone: one piece, no power. Only ore and ingots
/// can be ground; plates, wires and the other forms are refused.
pub fn click(piece: Piece) -> Option<Ground> {
    let quarters = match piece {
        Piece::Ore(q) => q,
        Piece::Form(Form::Ingot) => Form::Ingot.quarters(),
        Piece::Form(_) => return None,
    };
    Some(Ground {
        powder: quarters / 4,
        fines: quarters % 4,
    })
}

/// What a scrubber did with the soot of the exhaust port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scrubbed {
    /// Carbon powder sent to the warehouse.
    pub carbon: u64,
    /// Soot not enough for another batch; it stays at the port.
    pub left: u64,
}

/// Reprocesses `soot` into carbon powder in whole batches of `soot_per_batch`
/// giving `carbon_per_batch` (the design gives neither, so the caller does).
pub fn scrub(soot: u64, soot_per_batch: u64, carbon_per_batch: u64) -> Scrubbed {
    let batches = soot.checked_div(soot_per_batch).unwrap_or(0);
    Scrubbed {
        carbon: batches * carbon_per_batch,
        left: soot - batches * soot_per_batch,
    }
}

/// Uranium fines a depleted rod gives back: only a rod whose strength is 0 can
/// be recovered, and it returns exactly the `uranium_quarters` it was made from
/// (the design gives no figure), so nothing is created or lost.
pub fn recover_depleted(strength: u64, uranium_quarters: u64) -> Option<u64> {
    (strength == 0).then_some(uranium_quarters)
}
