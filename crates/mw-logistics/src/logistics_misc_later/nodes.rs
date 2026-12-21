//! Retriever node, fluid transfer node and the frequency barrel.

use crate::logistics_transfer_nodes::{interval_ms, BOOST_MAX, NODE_INTERVAL_MS};
use crate::store::{ItemStore, Tank};
use crate::{ItemId, Stack};
use std::collections::BTreeMap;

/// Items one retriever pull takes at most.
pub const RETRIEVER_PACKET: u32 = 4;
/// Millilitres one fluid node pull takes at most.
pub const FLUID_NODE_ML: u32 = 500;
/// Items of one kind a frequency barrel holds.
pub const FREQ_BARREL_MAX: u32 = 4_096;

/// Retriever node: sits on a destination container and pulls what it needs
/// from supplying containers, one packet a second, exactly as much as is
/// missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retriever {
    /// (item, amount to keep in the container).
    pub wants: Vec<(ItemId, u32)>,
    next_ms: u64,
}

impl Retriever {
    /// A retriever created at `now_ms`; the first pull is one interval later.
    pub fn new(now_ms: u64) -> Self {
        Self {
            wants: Vec::new(),
            next_ms: now_ms + NODE_INTERVAL_MS,
        }
    }

    /// Runs every pull due up to `until_ms`. `have` says how much of an
    /// item the target holds. Each pull serves the first want that is short
    /// and some supplier (in the given order) can fill. Returns items moved.
    pub fn run(
        &mut self,
        until_ms: u64,
        have: &dyn Fn(ItemId) -> u32,
        target: &mut dyn ItemStore,
        suppliers: &mut [&mut dyn ItemStore],
    ) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += NODE_INTERVAL_MS;
            for &(item, keep) in &self.wants {
                let missing = keep.saturating_sub(have(item));
                let n = missing.min(RETRIEVER_PACKET);
                if n == 0 {
                    continue;
                }
                let Some(s) = suppliers.iter_mut().find_map(|s| s.take(n, &|x| x == item)) else {
                    continue;
                };
                let put = target.give(s);
                if put < s.count {
                    // Refused cargo goes back to the first supplier.
                    suppliers[0].give(Stack {
                        item,
                        count: s.count - put,
                    });
                }
                moved += put;
                break;
            }
        }
        moved
    }
}

/// Fluid transfer node: draws up to [`FLUID_NODE_ML`] from the tank it
/// sits on into an ordered list of destination tanks, one pull per interval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidNode {
    order: Vec<u32>,
    kits: u8,
    next_ms: u64,
}

impl FluidNode {
    /// A node created at `now_ms`.
    pub fn new(now_ms: u64) -> Self {
        Self {
            order: Vec::new(),
            kits: 0,
            next_ms: now_ms + NODE_INTERVAL_MS,
        }
    }

    /// Appends a destination id (once).
    pub fn add_destination(&mut self, id: u32) {
        if !self.order.contains(&id) {
            self.order.push(id);
        }
    }

    /// Fits a speed kit; `false` at [`BOOST_MAX`].
    pub fn add_kit(&mut self) -> bool {
        if self.kits >= BOOST_MAX {
            return false;
        }
        self.kits += 1;
        true
    }

    /// Runs every pull due up to `until_ms`; what a destination refuses
    /// goes back into `source`. Returns millilitres moved.
    pub fn run(&mut self, until_ms: u64, source: &mut Tank, dests: &mut [(u32, &mut Tank)]) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += interval_ms(self.kits);
            let Some((fluid, mut left)) = source.drain(FLUID_NODE_ML) else {
                continue;
            };
            for id in &self.order {
                let Some((_, t)) = dests.iter_mut().find(|(d, _)| d == id) else {
                    continue;
                };
                let put = t.fill(fluid, left).unwrap_or(0);
                left -= put;
                moved += put;
                if left == 0 {
                    break;
                }
            }
            if left > 0 {
                let _ = source.fill(fluid, left);
            }
        }
        moved
    }
}

/// Who may see a frequency barrel's stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// Anyone with the code.
    Public,
    /// Only the owner (by player id).
    Private(u32),
}

/// Why a barrel refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarrelError {
    /// Code above 999.
    BadCode,
    /// The barrel is locked to another kind.
    WrongKind,
}

/// Frequency barrels: barrels with one (scope, code) share one stock of a
/// single item kind, [`FREQ_BARREL_MAX`] items at most. The kind lock is set
/// by the first item and released when the stock is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FreqBarrels {
    stock: BTreeMap<(Scope, u16), (ItemId, u32)>,
}

impl FreqBarrels {
    /// Puts items in; returns how many fitted.
    pub fn insert(&mut self, scope: Scope, code: u16, stack: Stack) -> Result<u32, BarrelError> {
        if code > 999 {
            return Err(BarrelError::BadCode);
        }
        let e = self.stock.entry((scope, code)).or_insert((stack.item, 0));
        if e.0 != stack.item {
            return Err(BarrelError::WrongKind);
        }
        let n = stack.count.min(FREQ_BARREL_MAX - e.1);
        e.1 += n;
        if e.1 == 0 {
            self.stock.remove(&(scope, code));
        }
        Ok(n)
    }

    /// Takes up to `n` items out; an emptied barrel forgets its kind.
    pub fn take(&mut self, scope: Scope, code: u16, n: u32) -> Option<Stack> {
        let e = self.stock.get_mut(&(scope, code))?;
        let k = n.min(e.1);
        e.1 -= k;
        let out = Stack {
            item: e.0,
            count: k,
        };
        if e.1 == 0 {
            self.stock.remove(&(scope, code));
        }
        (k > 0).then_some(out)
    }

    /// The locked kind and the stock, if any.
    pub fn stock(&self, scope: Scope, code: u16) -> Option<(ItemId, u32)> {
        self.stock.get(&(scope, code)).copied()
    }
}
