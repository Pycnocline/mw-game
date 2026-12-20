//! Early pipe rules: sealed pipes, plugs, the fork and sorter exit choice,
//! and the three ways to drive an extractor (hand crank, clockwork box,
//! small driver).
//!
//! Everything builds on the existing [`Pipes`], [`Junction`] and [`Pump`]; this
//! module adds the content rules around them. Integer arithmetic only, and
//! time is whatever game time the caller passes in.

use crate::belt::{Segment, PACKET};
use crate::junction::{Junction, MAX_LIST};
use crate::pipes::{Pipes, Removed};
use crate::pump::{Drive, Pump};
use crate::route::{Arbiter, RoundRobin, Topology};
use crate::tier::{Class, Material, PipeRules, Size, TierRules};
use crate::{Blocked, Cell, ItemId, Stack};
use std::collections::BTreeMap;

/// Items one extraction moves at most.
pub const EXTRACT_PACKET: u32 = PACKET;
/// Highest sealed pipe tier.
pub const MAX_PIPE_TIER: u8 = 7;

/// Block name of the sealed pipe of `tier`.
pub fn sealed_name(tier: u8) -> Option<String> {
    (tier <= MAX_PIPE_TIER).then(|| format!("base:pipe_sealed_t{tier}"))
}

/// Segment speed of a sealed pipe: the same throughput as the open pipe of its tier.
pub fn sealed_segment(tier: u8) -> Option<Segment> {
    (tier <= MAX_PIPE_TIER).then(|| {
        let m = Material {
            class: Class::Metal,
            tier: u32::from(tier),
        };
        TierRules.item_segment(m, Size::Standard)
    })
}

/// What happens to a pipe piece taken down with the wrench.
#[derive(Debug)]
pub enum Broken {
    /// An open pipe: the cargo drops out and the caller scatters it.
    Scattered {
        /// The empty piece.
        segment: Segment,
        /// The cargo that fell out, if any.
        cargo: Option<Stack>,
    },
    /// A sealed pipe: cargo and progress stay inside the piece.
    Sealed(Removed),
}

/// Takes the piece at `at` down. `sealed` says which kind the piece is.
pub fn break_pipe(pipes: &mut Pipes, at: Cell, sealed: bool) -> Option<Broken> {
    let removed = pipes.remove(at)?;
    if sealed {
        return Some(Broken::Sealed(removed));
    }
    let (segment, cargo) = removed.unpack();
    Some(Broken::Scattered { segment, cargo })
}

/// Puts a sealed piece back with its cargo and progress.
pub fn place_sealed(pipes: &mut Pipes, at: Cell, piece: Removed) -> Result<(), Removed> {
    pipes.restore(at, piece)
}

/// Face number from `from` to the adjacent cell `to`, in the pipe numbering:
/// 0 to 2 are minus x, y, z; 3 to 5 are plus z, y, x.
pub fn face_toward(from: Cell, to: Cell) -> Option<u8> {
    (0..6u8).find(|&f| {
        let axis = f.min(5 - f) as usize;
        let step = if f < 3 { -1 } else { 1 };
        let mut n = from;
        n[axis] = n[axis].checked_add(step).unwrap_or(n[axis]);
        n == to
    })
}

/// Next face when the wrench rotates a face part: 0, 1, ... 5, then 0.
pub fn rotate_face(face: u8) -> u8 {
    (face + 1) % 6
}

/// Plugs fitted on pipe faces. A plugged face is cut on both sides of the join.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plugs {
    masks: BTreeMap<Cell, u8>,
}

impl Plugs {
    /// Fits a plug on `face` of `cell`. False when the face is bad or already plugged.
    pub fn fit(&mut self, cell: Cell, face: u8) -> bool {
        if face > 5 || self.plugged(cell, face) {
            return false;
        }
        *self.masks.entry(cell).or_default() |= 1 << face;
        true
    }

    /// Takes the plug off. False when there was none.
    pub fn remove(&mut self, cell: Cell, face: u8) -> bool {
        if !self.plugged(cell, face) {
            return false;
        }
        if let Some(m) = self.masks.get_mut(&cell) {
            *m &= !(1 << face);
        }
        true
    }

    /// Whether `face` of `cell` carries a plug.
    pub fn plugged(&self, cell: Cell, face: u8) -> bool {
        face < 6 && self.masks.get(&cell).is_some_and(|m| m & (1 << face) != 0)
    }

    /// Whether the join between adjacent cells is cut by a plug on either end.
    pub fn cuts(&self, a: Cell, b: Cell) -> bool {
        let at = |x, y| face_toward(x, y).is_some_and(|f| self.plugged(x, f));
        at(a, b) || at(b, a)
    }
}

/// A topology with the plug cuts applied on top of an inner one.
pub struct Plugged<'a> {
    /// The pipes as built.
    pub inner: &'a dyn Topology,
    /// The plugs fitted.
    pub plugs: &'a Plugs,
}

impl Topology for Plugged<'_> {
    fn neighbors(&self, cell: Cell, out: &mut Vec<Cell>) {
        let mut all = Vec::new();
        self.inner.neighbors(cell, &mut all);
        out.extend(all.into_iter().filter(|&n| !self.plugs.cuts(cell, n)));
    }
}

/// Fork pipe: hands packets to the exit faces in turn, skipping full exits.
/// The rotation pointer is part of the saved state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fork {
    /// The rotation pointer: the face last used.
    pub rotation: RoundRobin,
}

impl Fork {
    /// Picks the next exit face above the last one used (wrapping) among
    /// `faces` for which `can_accept(face)` holds.
    pub fn choose(&mut self, faces: &[u8], can_accept: &dyn Fn(u8) -> bool) -> Result<u8, Blocked> {
        if faces.is_empty() {
            return Err(Blocked::NoRoute);
        }
        let mut ready: Vec<u32> = faces
            .iter()
            .copied()
            .filter(|&f| can_accept(f))
            .map(u32::from)
            .collect();
        ready.sort_unstable();
        ready.dedup();
        if ready.is_empty() {
            return Err(Blocked::ReceiverFull);
        }
        Ok(self.rotation.pick(&ready) as u8)
    }
}

/// Why a sorter list was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SorterError {
    /// More than [`MAX_LIST`] items.
    ListTooLong,
    /// Face is not 0 to 5.
    BadFace,
}

/// Sorter pipe: one whitelist of up to 6 items per exit face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sorter(Junction);

impl Default for Sorter {
    fn default() -> Self {
        Self(Junction::new(6))
    }
}

impl Sorter {
    /// Sets the whitelist of an exit face.
    pub fn set_list(&mut self, face: u8, list: Vec<ItemId>) -> Result<(), SorterError> {
        if face > 5 {
            return Err(SorterError::BadFace);
        }
        if list.len() > MAX_LIST {
            return Err(SorterError::ListTooLong);
        }
        self.0.set_list(face as usize, list);
        Ok(())
    }

    /// Picks the exit face for `item` among the faces that are exits.
    /// Faces outside `exits` never take cargo.
    pub fn choose(
        &mut self,
        item: ItemId,
        exits: &[u8],
        can_accept: &dyn Fn(u8) -> bool,
    ) -> Result<u8, Blocked> {
        let ok = |f: usize| exits.contains(&(f as u8)) && can_accept(f as u8);
        self.0.choose(item, &ok).map(|f| f as u8)
    }
}

/// Hand crank: one pull per right click.
pub fn hand_crank() -> Pump {
    Pump::new(Drive::Hand)
}

/// Clockwork box: unwound; wind it up to 20 turns, one turn released per second.
pub fn clockwork_box() -> Pump {
    Pump::new(Drive::Clockwork { turns: 0 })
}

/// Small driver: one pull per second, 2 energy units each.
pub fn small_driver() -> Pump {
    Pump::new(Drive::Motor)
}
