//! Non-exposing item port handles for logistics faces.
//!
//! A [`PortHandle`] only mediates item I/O (`give`, `take`, `take_any`, `held`,
//! `takeable`, `peek`) and side-mode filtering against a mirrored [`PortState`].
//! It never holds a `Weak<RwLock<Machine>>`, never lets callers touch orders,
//! batches, gates, or power ports, and never sets `Plant`'s `exposed` flag.
mod plant;
use super::{read_lock, write_lock, Notice};
use crate::face_mode::FaceMode;
use crate::inventory::Inventory;
use crate::machine::Machine;
use crate::recipe::ItemId;
use mw_logistics::Stack;
pub(super) use plant::Ports;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// Machine ids whose port has transfers to apply or a mirror to renew, in
/// arrival order. An id is queued when either flag turns on, so a step only
/// visits ports that something touched.
#[derive(Default)]
struct Queue(Mutex<Vec<usize>>);

impl Queue {
    fn push(&self, id: usize) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(id);
    }

    fn drain(&self) -> Vec<usize> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

type Deltas = (Vec<(ItemId, u32)>, Vec<(ItemId, u32)>);

struct PortState {
    alive: bool,
    input: Inventory,
    output: Inventory,
    faces: u16,
    given: Vec<(ItemId, u32)>,
    taken: Vec<(ItemId, u32)>,
}

impl PortState {
    fn from_machine(machine: &Machine) -> Self {
        Self {
            alive: true,
            input: machine.input.clone(),
            output: machine.output.clone(),
            faces: machine.faces(),
            given: Vec::new(),
            taken: Vec::new(),
        }
    }

    fn open(&self, side: Option<usize>, out: bool) -> bool {
        let Some(side) = side else { return true };
        let mode = FaceMode::of(self.faces, side);
        if out {
            mode.gives()
        } else {
            mode.accepts()
        }
    }

    fn record_delta(list: &mut Vec<(ItemId, u32)>, item: ItemId, count: u32) {
        if let Some(entry) = list.iter_mut().find(|(id, _)| *id == item) {
            entry.1 = entry.1.saturating_add(count);
        } else {
            list.push((item, count));
        }
    }

    fn take_deltas(&mut self) -> Deltas {
        (
            std::mem::take(&mut self.given),
            std::mem::take(&mut self.taken),
        )
    }
}

/// Scoped, non-exposing handle to a machine's item port mirror.
#[derive(Clone)]
pub(crate) struct PortHandle(Arc<Port>);

struct Port {
    id: usize,
    queue: Arc<Queue>,
    state: RwLock<PortState>,
    pending: AtomicBool,
    dirty: AtomicBool,
    /// Renewals of the mirror: the only thing that makes an empty output give again.
    supply: Arc<AtomicU64>,
}

impl PortHandle {
    fn new(id: usize, queue: &Arc<Queue>, machine: &Machine) -> Self {
        Self(Arc::new(Port {
            id,
            queue: queue.clone(),
            state: RwLock::new(PortState::from_machine(machine)),
            pending: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
            supply: Arc::default(),
        }))
    }

    fn mark_pending(&self) {
        if !self.0.pending.swap(true, Ordering::AcqRel) {
            self.0.queue.push(self.0.id);
        }
    }

    pub(super) fn has_pending(&self) -> bool {
        self.0.pending.load(Ordering::Acquire)
    }

    pub(super) fn has_dirty(&self) -> bool {
        self.0.dirty.load(Ordering::Acquire)
    }

    pub(super) fn take_deltas(&self) -> Deltas {
        if !self.has_pending() {
            return (Vec::new(), Vec::new());
        }
        let mut s = write_lock(&self.0.state);
        self.0.pending.store(false, Ordering::Release);
        s.take_deltas()
    }

    pub(super) fn mark_dirty(&self) {
        if !self.0.dirty.swap(true, Ordering::AcqRel) {
            self.0.queue.push(self.0.id);
        }
    }

    pub(crate) fn supply(&self) -> Arc<AtomicU64> {
        self.0.supply.clone()
    }

    pub(super) fn retire(&self) -> Deltas {
        let mut s = write_lock(&self.0.state);
        s.alive = false;
        self.0.pending.store(false, Ordering::Release);
        self.0.dirty.store(false, Ordering::Release);
        s.take_deltas()
    }

    pub(super) fn refresh(&self, machine: &Machine) {
        let mut s = write_lock(&self.0.state);
        if s.alive && s.given.is_empty() && s.taken.is_empty() {
            s.input.copy_from(&machine.input);
            s.output.copy_from(&machine.output);
            s.faces = machine.faces();
            self.0.dirty.store(false, Ordering::Release);
            self.0.supply.fetch_add(1, Ordering::AcqRel);
        } else if s.alive {
            // Transfers still wait to be applied. The next flush applies them
            // and renews the mirror; until then the port refuses more.
            self.mark_dirty();
        }
    }

    pub(crate) fn give(&self, side: Option<usize>, stack: Stack, notice: &Notice) -> u32 {
        if self.has_dirty() {
            return 0;
        }
        let mut s = write_lock(&self.0.state);
        if !s.alive || !s.open(side, false) {
            return 0;
        }
        let n = s.input.insert(stack.item, stack.count);
        if n > 0 {
            PortState::record_delta(&mut s.given, stack.item, n);
            self.mark_pending();
            drop(s);
            notice.changed();
        }
        n
    }

    pub(crate) fn take(
        &self,
        side: Option<usize>,
        max: u32,
        catalog_end: ItemId,
        outputs: &[ItemId],
        filter: &dyn Fn(ItemId) -> bool,
        notice: &Notice,
    ) -> Option<Stack> {
        if self.has_dirty() {
            return None;
        }
        let mut s = write_lock(&self.0.state);
        if !s.alive || !s.open(side, true) {
            return None;
        }
        for item in (0..catalog_end)
            .chain(outputs.iter().copied())
            .filter(|&i| filter(i))
        {
            let count = s.output.extract(item, max);
            if count > 0 {
                PortState::record_delta(&mut s.taken, item, count);
                self.mark_pending();
                drop(s);
                notice.changed();
                return Some(Stack { item, count });
            }
        }
        None
    }

    pub(crate) fn take_any(
        &self,
        side: Option<usize>,
        max: u32,
        catalog_end: ItemId,
        outputs: &[ItemId],
        notice: &Notice,
    ) -> Option<Stack> {
        if catalog_end == 0 {
            return self.take(side, max, catalog_end, outputs, &|_| true, notice);
        }
        if self.has_dirty() {
            return None;
        }
        let mut s = write_lock(&self.0.state);
        if !s.alive || !s.open(side, true) {
            return None;
        }
        let (item, count) = s.output.take_first(catalog_end, max)?;
        PortState::record_delta(&mut s.taken, item, count);
        self.mark_pending();
        drop(s);
        notice.changed();
        Some(Stack { item, count })
    }

    pub(crate) fn held(&self, item: ItemId) -> Option<u32> {
        if self.has_dirty() {
            return None;
        }
        let s = read_lock(&self.0.state);
        s.alive.then(|| s.input.count(item))
    }

    pub(crate) fn takeable(&self, side: Option<usize>, item: ItemId) -> Option<u32> {
        if self.has_dirty() {
            return None;
        }
        let s = read_lock(&self.0.state);
        s.alive.then(|| {
            if s.open(side, true) {
                s.output.count(item)
            } else {
                0
            }
        })
    }

    pub(crate) fn peek(
        &self,
        side: Option<usize>,
        catalog_end: ItemId,
        outputs: &[ItemId],
        filter: &dyn Fn(ItemId) -> bool,
    ) -> Option<Stack> {
        if self.has_dirty() {
            return None;
        }
        let s = read_lock(&self.0.state);
        if !s.alive || !s.open(side, true) {
            return None;
        }
        (0..catalog_end)
            .chain(outputs.iter().copied())
            .filter(|&i| filter(i))
            .map(|item| Stack {
                item,
                count: s.output.count(item),
            })
            .find(|st| st.count > 0)
    }
}

pub(super) fn apply_deltas(
    machine: &mut Machine,
    given: Vec<(ItemId, u32)>,
    taken: Vec<(ItemId, u32)>,
) {
    for (item, count) in given {
        machine.input.insert(item, count);
    }
    for (item, count) in taken {
        machine.output.extract(item, count);
    }
}
