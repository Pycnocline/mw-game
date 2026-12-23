//! Page-parallel advance path for plants carrying window-capable `PowerClient`s.
//!
//! Preserves exact step-by-step equivalence with [`Plant::advance_to`]:
//! running batches first, then clients in registration order, then new batch
//! starts in ascending machine-id order. Dry machines run across pages on the
//! caller's [`PageExecutor`]; machines with tanks or source gates stay strictly
//! ordered so shared tanks and field draws never depend on thread count.
use super::parallel_stats::{ParallelStats, RowState, RunMask};
use super::solve::Request;
use super::turns::Starter;
use super::{read_lock, write_lock, Plant};
use mw_power::{LoadReq, PageExecutor, Wait};
use std::sync::OnceLock;

struct PageLoads {
    running: Vec<(usize, usize, LoadReq)>,
    starts: Vec<(usize, u64, LoadReq)>,
    seq_limits: Vec<(usize, u64)>,
    batch_counts: Vec<usize>,
}

struct PageLimit {
    dt: u64,
    safe: u64,
}

impl Plant {
    pub(super) fn advance_parallel_clients(
        &mut self,
        target_ms: u64,
        pool: &impl PageExecutor,
        page_size: usize,
    ) -> Result<ParallelStats, &'static str> {
        let mut stats = ParallelStats::default();
        self.flush_ports();
        self.refresh_stale_ports();
        loop {
            self.flush_ports();
            let now = self.now;
            for (_, client) in &mut self.clients {
                client.refuel(&mut self.grid, now);
            }
            let cells_ro = &self.parallel.cells;
            let n_machines = cells_ro.len();
            let n_pages = n_machines.div_ceil(page_size);
            let collected = pool.generate(n_pages, 1, |page_idx| {
                let start = page_idx * page_size;
                let end = (start + page_size).min(n_machines);
                let mut out = PageLoads {
                    running: Vec::new(),
                    starts: Vec::new(),
                    seq_limits: Vec::new(),
                    batch_counts: Vec::with_capacity(end - start),
                };
                for (offset, cell) in cells_ro[start..end].iter().enumerate() {
                    let row = start + offset;
                    let machine = read_lock(cell);
                    out.batch_counts.push(machine.batches.len());
                    for (idx, batch) in machine.batches.iter().enumerate() {
                        out.running
                            .push((row, idx, machine.load(0, batch.mode, batch.min_tier)));
                    }
                    if let (Ok(count), Some((mode, min_tier))) =
                        (machine.startable(), machine.candidate())
                    {
                        let left = u64::MAX - machine.next_seq;
                        if count > left {
                            out.seq_limits.push((row, left));
                        }
                        out.starts
                            .push((row, count, machine.load(0, mode, min_tier)));
                    }
                }
                out
            });

            let mut loads = Vec::with_capacity(n_machines);
            let mut keys = Vec::with_capacity(n_machines);
            let mut powered = Vec::with_capacity(n_machines);
            let mut sequence_limits = Vec::new();
            for page in &collected {
                for &count in &page.batch_counts {
                    powered.push(RowState {
                        running: RunMask::with_len(count),
                        starts: None,
                        wait: Wait::None,
                    });
                }
                for &(row, idx, mut req) in &page.running {
                    req.id = loads.len();
                    loads.push(req);
                    keys.push(Request::Running(row, idx));
                }
            }
            let mut client_spans = Vec::with_capacity(self.clients.len());
            for (_, client) in &self.clients {
                let start = loads.len();
                for mut req in client.requests(now) {
                    req.id = loads.len();
                    loads.push(req);
                    keys.push(Request::Client);
                }
                client_spans.push(start..loads.len());
            }
            for page in collected {
                sequence_limits.extend(page.seq_limits);
                for (row, count, load) in page.starts {
                    powered[row].starts = Some(0);
                    Starter { row, count, load }.push(&mut loads, &mut keys);
                }
            }

            let alloc = self.dispatch_scheduled(&loads, pool);
            let spec = self.grid.spec();
            if spec.links.is_empty() && spec.sources.len() == 1 {
                stats.star_solves += 1;
            } else if spec.links.len() >= spec.nodes.saturating_sub(1) && spec.nodes > 1 {
                stats.mesh_solves += 1;
            } else {
                stats.radial_solves += 1;
            }
            for (result, key) in alloc.loads.iter().zip(keys) {
                let row = match key {
                    Request::Client => continue,
                    Request::Running(row, _) | Request::Start(row) => row,
                };
                let state = &mut powered[row];
                let ok = result.granted == loads[result.id].demand;
                if let Request::Running(_, idx) = key {
                    state.running.set(idx, ok);
                } else {
                    *state.starts.as_mut().expect("start request") += u64::from(ok);
                }
                if !ok && state.wait == Wait::None {
                    state.wait = result.wait;
                }
            }
            for (row, left) in sequence_limits {
                if powered[row].starts.is_some_and(|n| n > left) {
                    return Err("machine sequence exhausted");
                }
            }
            for ((_, client), span) in self.clients.iter_mut().zip(client_spans) {
                let granted: Vec<_> = alloc.loads[span].iter().map(|r| r.granted).collect();
                client.step(now, &granted);
            }
            self.flush_ports();

            let cells_ro = &self.parallel.cells;
            let mut shared_flags = vec![Vec::new(); n_pages];
            let mut limit_slots = Vec::with_capacity(n_pages);
            limit_slots.resize_with(n_pages, OnceLock::new);
            let compute_limits = now < target_ms;
            pool.for_each(&mut powered, page_size, |start, slice| {
                let mut shared_rows = Vec::new();
                let (mut dt, mut safe) = (u64::MAX, u64::MAX);
                for (offset, state) in slice.iter_mut().enumerate() {
                    let row = start + offset;
                    let mut machine = write_lock(&cells_ro[row]);
                    let has_shared = machine.gate.is_some()
                        || !machine.tanks_in.is_empty()
                        || !machine.tanks_out.is_empty();
                    if has_shared && state.starts.is_some_and(|n| n > 0) {
                        shared_rows.push(row);
                        continue;
                    }
                    if let Some(n) = state.starts {
                        machine.start(n);
                        state.running.extend_true(n as usize);
                    }
                    machine.last_wait = state.wait;
                    if compute_limits {
                        let (next, s) = machine.event_limits(state.running.as_slice());
                        dt = dt.min(next);
                        safe = safe.min(s);
                    }
                }
                let _ = limit_slots[start / page_size].set((shared_rows, PageLimit { dt, safe }));
            });
            let (mut dt, mut safe_ms) = (target_ms - now, u64::MAX);
            for (slot, dst) in limit_slots.into_iter().zip(&mut shared_flags) {
                if let Some((rows, l)) = slot.into_inner() {
                    *dst = rows;
                    dt = dt.min(l.dt);
                    safe_ms = safe_ms.min(l.safe);
                }
            }
            for row in shared_flags.into_iter().flatten() {
                let state = &mut powered[row];
                let mut machine = write_lock(&self.parallel.cells[row]);
                if let Some(n) = state.starts {
                    machine.start(n);
                    state.running.extend_true(n as usize);
                }
                machine.last_wait = state.wait;
                if compute_limits {
                    let (next, s) = machine.event_limits(state.running.as_slice());
                    dt = dt.min(next);
                    safe_ms = safe_ms.min(s);
                }
            }
            self.flows = alloc;
            self.refresh_ports();
            if now == target_ms {
                return Ok(stats);
            }
            if let Some(e) = self.grid.next_event_ms(&self.flows) {
                dt = dt.min(e);
            }
            for (_, client) in &self.clients {
                if let Some(e) = client.next_event_ms(now) {
                    dt = dt.min(e.saturating_sub(now).max(1));
                }
            }
            if dt > safe_ms {
                return Err("machine energy counter exhausted");
            }
            self.grid.advance(&self.flows, dt);
            let cells = &mut self.parallel.cells;
            let mut adv_slots = Vec::with_capacity(n_pages);
            adv_slots.resize_with(n_pages, OnceLock::new);
            let powered_ro = &powered;
            pool.for_each(&mut cells[..], page_size, |start, slice| {
                let mut tank_rows = Vec::new();
                for (offset, cell) in slice.iter().enumerate() {
                    let row = start + offset;
                    let mut machine = write_lock(cell);
                    if !machine.tanks_in.is_empty() || !machine.tanks_out.is_empty() {
                        tank_rows.push(row);
                        continue;
                    }
                    machine.advance(dt, powered_ro[row].running.as_slice());
                    machine.turn.wait(dt);
                }
                let _ = adv_slots[start / page_size].set(tank_rows);
            });
            for row in adv_slots
                .into_iter()
                .flat_map(|s| s.into_inner().unwrap_or_default())
            {
                let mut machine = write_lock(&cells[row]);
                machine.advance(dt, powered[row].running.as_slice());
                machine.turn.wait(dt);
            }
            self.now += dt;
            self.refresh_ports();
        }
    }
}
