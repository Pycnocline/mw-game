//! 稳定编号的生产计数视图，以及独立于可写机器接口的完整存档导出。
use super::{parallel::Cell, read_lock, resident::WIDTH, Machine, Plant};
use crate::{ItemId, MachineState};
use std::borrow::Cow;

/// One machine's production counters at the requested input and output item IDs.
/// Stock excludes reservations and the materials of running batches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProductionRow {
    /// Stable plant ID, potentially sparse after removals.
    pub id: usize,
    /// Cumulative energy consumption in milliunits.
    pub energy_used: u64,
    /// Sequence number to assign to the next batch.
    pub next_seq: u64,
    /// Ordered batches which have not started.
    pub remaining_batches: u64,
    /// Available stock in the requested input slot.
    pub input: u32,
    /// Completed stock in the requested output slot.
    pub output: u32,
}

/// A complete dashboard for a single-phase window with no additional stock.
/// Row IDs are dense and the first `running` machines have power.
#[derive(Clone, Copy, Debug)]
pub struct ProductionOverview<'a> {
    /// All installed machines, including those waiting for power.
    pub rows: &'a [ProductionRow],
    /// Number of machines running one batch each.
    pub running: usize,
    /// Shared progress of each running batch.
    pub progress_ms: u64,
}

impl ProductionRow {
    pub(super) fn has_other_stock(m: &Machine, items: (ItemId, ItemId)) -> bool {
        m.input.has_other_stock(items.0) || m.output.has_other_stock(items.1)
    }

    pub(super) fn read(id: usize, m: &Machine, items: (ItemId, ItemId)) -> Self {
        Self {
            id,
            energy_used: m.energy_used,
            next_seq: m.next_seq,
            remaining_batches: m.remaining_batches(),
            input: m.input.count(items.0),
            output: m.output.count(items.1),
        }
    }
}

impl Plant {
    /// Borrow the complete dashboard when the two tracked stock counts also
    /// equal the entire input and output inventories. Otherwise use machine views.
    pub fn production_overview(&self) -> Option<ProductionOverview<'_>> {
        if !self.parallel.isolated() {
            return None;
        }
        self.parallel.dense.as_ref()?.overview()
    }

    #[inline]
    fn snapshot_row(&self, id: usize, cell: &Cell, items: (ItemId, ItemId)) -> ProductionRow {
        if let Some(r) = &self.resident {
            if !self.parallel.exposed() {
                if let Some(row) = r.read(id, items) {
                    return row;
                }
            }
            self.publish_resident(id);
        }
        if let Some(dense) = &self.parallel.dense {
            if self.parallel.isolated() {
                return dense.read_other(id, &read_lock(cell), items);
            }
            self.parallel.publish(id);
        }
        ProductionRow::read(id, &read_lock(cell), items)
    }

    /// Snapshot every installed machine in ascending stable-ID order.
    ///
    /// A matching private production window lends its actual contiguous rows,
    /// including the unpowered suffix. Other items, layouts and exposed machines
    /// produce an owned snapshot. As for individual reads, external writers
    /// must be quiescent if the caller needs a single consistent world instant.
    pub fn production_snapshot(&self, input: ItemId, output: ItemId) -> Cow<'_, [ProductionRow]> {
        let items = (input, output);
        if let Some(rows) = self.parallel.snapshot(items) {
            return Cow::Borrowed(rows);
        }
        if self.resident.is_some() {
            return Cow::Owned(
                self.parallel
                    .cells
                    .iter()
                    .enumerate()
                    .map(|(id, cell)| self.snapshot_row(id, cell, items))
                    .collect(),
            );
        }
        Cow::Owned(
            self.machines
                .iter()
                .map(|(&id, cell)| self.snapshot_row(id, cell, items))
                .collect(),
        )
    }

    /// Borrow the same rows as [Self::production_snapshot] or construct the
    /// fallback snapshot in parallel. Sparse plants enumerate their stable IDs
    /// before dispatch. Workers write disjoint rows in ascending ID order.
    /// As with a serial snapshot, quiesce external writers for a consistent read.
    ///
    /// # Panics
    /// Panics for a zero page size.
    pub fn production_snapshot_parallel(
        &self,
        input: ItemId,
        output: ItemId,
        pool: &impl mw_power::PageExecutor,
        page_size: usize,
    ) -> Cow<'_, [ProductionRow]> {
        assert!(page_size > 0, "snapshot page size must be positive");
        let items = (input, output);
        if let Some(rows) = self.parallel.snapshot(items) {
            return Cow::Borrowed(rows);
        }

        let len = self.machines.len();
        if self.parallel.cells.len() == self.next_id {
            return Cow::Owned(pool.generate(len, page_size, |id| {
                self.snapshot_row(id, &self.parallel.cells[id], items)
            }));
        }
        // Removed blocks leave stable ID holes. Resolve each address once
        // during enumeration instead of doing another tree lookup per worker.
        let index: Vec<_> = self.machines.iter().collect();
        Cow::Owned(pool.generate(len, page_size, |i| {
            let (&id, cell) = index[i];
            self.snapshot_row(id, cell, items)
        }))
    }

    /// Reuse caller-owned storage for an ordered production read. Each worker writes
    /// its own pages. Holes and exposed machine handles retain their normal semantics.
    pub fn read_production_into(
        &self,
        input: ItemId,
        output: ItemId,
        pool: &impl mw_power::PageExecutor,
        rows: &mut Vec<ProductionRow>,
    ) {
        let items = (input, output);
        if let Some(snapshot) = self.parallel.snapshot(items) {
            rows.clear();
            rows.extend_from_slice(snapshot);
        } else if self.parallel.cells.len() == self.next_id && rows.len() == self.next_id {
            let resident = self.resident.as_ref().filter(|_| !self.parallel.exposed());
            pool.for_each(rows, WIDTH, |base, page| {
                if resident.is_some_and(|r| r.read_into(base, items, page)) {
                    return;
                }
                for (i, row) in page.iter_mut().enumerate() {
                    let id = base + i;
                    *row = self.snapshot_row(id, &self.parallel.cells[id], items);
                }
            });
        } else {
            *rows = self
                .production_snapshot_parallel(input, output, pool, WIDTH)
                .into_owned();
        }
    }

    /// Capture the complete save record without publishing other machines.
    /// Panics for removed or unknown IDs, as does `Plant::machine`.
    pub fn machine_state(&self, id: usize) -> MachineState {
        if let Some(dense) = &self.parallel.dense {
            let machine = read_lock(&self.parallel.cells[id]);
            return dense.capture(id, &machine);
        }
        self.machine(id).capture()
    }
}
