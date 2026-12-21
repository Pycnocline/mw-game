//! 对照完整求解器，包括连续编号、每条线路的占用与拒绝原因。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Default)]
struct Reverse(AtomicUsize);

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, part) in data.chunks_mut(size).enumerate().rev() {
            self.0.fetch_add(1, Ordering::Relaxed);
            f(i * size, part);
        }
    }
}

fn network(branches: usize) -> Grid {
    Grid::new(GridSpec {
        nodes: branches + 1,
        links: (1..=branches).map(|n| cable(0, n, 7, 60_001)).collect(),
        sources: vec![free(0, 7, 8, 0, 1, 100_000)],
        stores: vec![],
    })
}

#[derive(Default)]
struct Batch {
    running: Vec<LoadReq>,
    starts: Vec<LoadReq>,
    dirty: bool,
}

fn batches(count: usize, size: usize) -> Vec<Batch> {
    (0..count)
        .map(|p| {
            let mut batch = Batch::default();
            for i in (0..size).rev() {
                // 局部序号重复，同一端口可被在制和开工请求共享。
                let req = load(i % 5, 1 + (i + p) % 8, 7, 8, 10);
                if (i + p) % 3 == 0 {
                    batch.running.push(req);
                } else {
                    batch.starts.push(req);
                }
            }
            batch
        })
        .collect()
}

#[derive(Default)]
struct Driver {
    fixed: bool,
    plan: StarDispatch,
    out: Arc<Allocation>,
    pool: Reverse,
}

impl Driver {
    fn update(&mut self, grid: &Grid, batches: &[Batch]) -> Option<usize> {
        let page = |i: usize| {
            let p = &batches[i];
            (&p.running[..], &p.starts[..], p.dirty)
        };
        if self.fixed {
            self.plan
                .update_partition(grid, batches.len(), page, &mut self.out, &self.pool)
        } else {
            self.plan
                .update(grid, batches.len(), page, &mut self.out, &self.pool)
        }
    }

    fn verify(&mut self, grid: &Grid, batches: &[Batch]) {
        let mut loads: Vec<_> = batches
            .iter()
            .flat_map(|p| &p.running)
            .chain(batches.iter().flat_map(|p| &p.starts))
            .copied()
            .collect();
        for (id, req) in loads.iter_mut().enumerate() {
            req.id = id;
        }
        let full = FlowAllocator.allocate(&grid.allocation_input(&loads));
        let cutoff = full.loads.iter().take_while(|l| l.granted != 0).count();
        assert_eq!(self.update(grid, batches), Some(cutoff));
        assert_eq!(*self.out, full);
    }

    fn fallback(&mut self, grid: &Grid, batches: &[Batch]) {
        let old = self.out.clone();
        assert_eq!(self.update(grid, batches), None);
        assert!(Arc::ptr_eq(&old, &self.out));
    }
}

#[test]
fn changes_in_supply_move_the_cutoff_without_rescheduling_clean_batches() {
    let mut grid = network(8);
    let mut batches = batches(17, 256);
    let mut d = Driver::default();
    grid.set_free_output(0, 100_000);
    d.verify(&grid, &batches);
    assert_eq!(d.pool.0.swap(0, Ordering::Relaxed), batches.len());
    let all = d.out.clone();
    grid.set_free_output(0, 22_333);
    d.verify(&grid, &batches);
    assert_eq!(all.source_out, [43_520]);
    assert!(all.loads.iter().all(|l| l.granted == 10));
    let keep = d.out.clone();
    grid.set_free_output(0, 22_331);
    d.verify(&grid, &batches);
    assert!(Arc::ptr_eq(&keep, &d.out));
    drop(keep);

    let storage = d.out.loads.as_ptr();
    let running: usize = batches.iter().map(|p| p.running.len()).sum();
    let boundary = running as u64 * 10;
    for power in [0, 9, 10, 957, boundary - 1, boundary, boundary + 10, 43_520] {
        grid.set_free_output(0, power);
        d.verify(&grid, &batches);
        assert_eq!(storage, d.out.loads.as_ptr());
    }
    batches[7].starts[1].port.node = 3;
    batches[7].dirty = true;
    d.verify(&grid, &batches);
    assert_eq!(d.pool.0.load(Ordering::Relaxed), 0);
    // 外部替换了输出，即使申请、供电和截止点完全没变也须重建。
    batches[7].dirty = false;
    d.out = Arc::default();
    d.verify(&grid, &batches);
}

#[test]
fn sparse_batch_changes_reconnect_and_reorder_both_priority_groups() {
    let mut grid = network(8);
    let mut batches = batches(11, 25);
    let mut d = Driver::default();
    for n in 0..70 {
        let i = n * 7 % 11;
        let p = &mut batches[i];
        p.dirty = true;
        match n % 5 {
            0 => p.starts.swap(0, 2),
            1 => p.running.push(p.starts.pop().unwrap()),
            2 => p.starts[3].port.node = (n * 3) % 8 + 1,
            3 => p.starts.push(load(2, 1, 7, 1, 10)),
            _ => {
                p.running.pop();
            }
        }
        if n == 31 {
            let mut links = grid.spec().links.clone();
            links.reverse();
            grid.set_network(9, links);
        }
        if n == 50 {
            d.plan.clear();
        }
        grid.set_free_output(0, (n * 683 % 3000) as u64);
        d.verify(&grid, &batches);
        batches[i].dirty = false;
    }
    batches.pop();
    d.verify(&grid, &batches);
    for p in &mut batches {
        for r in p.starts.iter_mut().chain(&mut p.running) {
            r.demand = 3;
        }
        p.dirty = true;
    }
    d.verify(&grid, &batches);
}

#[test]
fn unproven_inputs_never_publish_and_force_a_clean_rebuild() {
    let mut grid = network(8);
    grid.set_free_output(0, 900);
    let mut batches = batches(5, 16);
    let mut d = Driver::default();
    d.verify(&grid, &batches);
    for bad in [
        load(0, 1, 7, 1, 0),
        load(0, 1, 7, 1, 9),
        load(0, 0, 7, 1, 10),
        load(0, usize::MAX, 7, 1, 10),
        load(0, 1, 1, 1, 10),
        load(0, 1, 7, 0, 10),
    ] {
        let old = std::mem::replace(&mut batches[2].running[1], bad);
        batches[2].dirty = true;
        d.fallback(&grid, &batches);
        batches[2].running[1] = old;
        batches[2].dirty = false;
        d.verify(&grid, &batches);
    }
    d.fallback(&grid, &[]);
    d.fallback(&grid, &[Batch::default()]);
    let mut spec = grid.spec().clone();
    spec.stores.push(store(0, 7, 1, 200, 0, ChargeMode::Any));
    d.fallback(&Grid::new(spec), &batches);
    let mut links = grid.spec().links.clone();
    links[0].capacity = 99;
    grid.set_network(9, links);
    d.fallback(&grid, &batches);
    let mut links = grid.spec().links.clone();
    links[1].a = 1;
    grid.set_network(9, links);
    d.fallback(&grid, &batches);
}

#[test]
fn fuel_remainders_and_source_limits_are_live_without_dirty_pages() {
    let mut spec = network(8).spec().clone();
    spec.sources[0].kind = SourceKind::Fuel;
    spec.sources[0].max_output = 315;
    let mut grid = Grid::new(spec);
    let batches = batches(7, 20);
    let mut d = Driver::default();
    grid.add_fuel(0, 457);
    d.verify(&grid, &batches);
    assert_eq!(d.out.source_out, [310]);
    grid.advance(&d.out, 1);
    d.verify(&grid, &batches);
    assert_eq!(d.out.source_out, [140]);
    grid.advance(&d.out, 1);
    d.verify(&grid, &batches);
    assert_eq!(d.out.source_out, [0]);
    grid.add_fuel(0, 3);
    d.verify(&grid, &batches);
    assert_eq!(d.out.source_out, [10]);
}

#[test]
fn fixed_partitions_change_only_priority_or_trigger_fresh_capacity_checks() {
    let mut grid = network(8);
    let mut batches = batches(9, 27);
    let mut d = Driver {
        fixed: true,
        ..Driver::default()
    };
    for i in 0..40 {
        let p = &mut batches[i % 9];
        p.dirty = true;
        if i % 3 == 0 {
            p.starts.push(p.running.pop().unwrap());
        } else {
            p.running.push(p.starts.pop().unwrap());
        }
        p.starts.reverse();
        grid.set_free_output(0, [0, 2500, 1211, 58, 2137][i % 5]);
        d.verify(&grid, &batches);
        batches[i % 9].dirty = false;
        for v in [1211, 1221, 1211] {
            grid.set_free_output(0, v);
            d.verify(&grid, &batches);
        }
    }
    let mut links = grid.spec().links.clone();
    links.reverse();
    grid.set_network(9, links);
    d.verify(&grid, &batches);
    batches[0].running.push(load(0, 1, 7, 1, 20));
    d.fallback(&grid, &batches);
    batches[0].running.pop();
    d.verify(&grid, &batches);
    let mut links = grid.spec().links.clone();
    links[0].capacity = 1;
    grid.set_network(9, links);
    d.fallback(&grid, &batches);
}
