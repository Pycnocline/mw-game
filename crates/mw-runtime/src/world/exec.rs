//! 确定性调度推进、阶段间事件排序与唤醒管理。

use crate::context::Context;
use crate::schedule::Batch;
use crate::system::{Stage, Wake};
use crate::world::{RunError, StepReport, World};
use rayon::prelude::*;
use std::sync::atomic::Ordering;
use std::time::Instant;

pub(super) fn advance(world: &mut World, ms: u64) -> Result<StepReport, RunError> {
    let target = world
        .now_ms
        .checked_add(ms)
        .ok_or(RunError::ClockOverflow)?;
    if ms == 0 {
        return Ok(StepReport::default());
    }
    let tick_ms = u64::from(world.cfg.tick_ms);
    let mut report = StepReport {
        ticks: ((target / tick_ms) - (world.now_ms / tick_ms)) as u32,
        systems_run: 0,
        batches: 0,
        max_batch_ns: 0,
    };
    while let Some(next_due) = next_due_up_to(&world.batches, target) {
        world.now_ms = next_due;
        run_timestamp(world, next_due, tick_ms, &mut report)?;
    }
    world.now_ms = target;
    expire_events(world, target, tick_ms);
    Ok(report)
}

fn next_due_up_to(batches: &[Batch], target: u64) -> Option<u64> {
    let mut earliest: Option<u64> = None;
    for batch in batches {
        for node in &batch.nodes {
            if let Some(due) = node.due {
                if due <= target {
                    earliest = Some(earliest.map_or(due, |e| e.min(due)));
                }
            }
        }
    }
    earliest
}

fn run_timestamp(
    world: &mut World,
    now_ms: u64,
    tick_ms: u64,
    report: &mut StepReport,
) -> Result<(), RunError> {
    #[cfg(feature = "telemetry")]
    let telemetry = world.telemetry.clone();
    #[cfg(feature = "telemetry")]
    let _span = telemetry.as_ref().map(|t| t.span("runtime.tick"));

    let mut cursor = 0usize;
    for stage in Stage::ALL {
        let start = cursor;
        while cursor < world.batches.len() && world.batches[cursor].stage == stage {
            let batch_due = run_batch(
                &mut world.batches[cursor],
                now_ms,
                tick_ms,
                world.cfg.seed,
                &world.registry,
                &mut world.views,
                &world.incoming,
                world.pool.as_deref(),
                report,
            )?;
            if batch_due {
                report.batches += 1;
            }
            cursor += 1;
        }
        swap_stage_events(world, start..cursor, now_ms, tick_ms);
    }
    expire_events(world, now_ms, tick_ms);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_batch(
    batch: &mut Batch,
    now_ms: u64,
    tick_ms: u64,
    seed: u64,
    registry: &crate::Registry,
    views: &mut crate::context::Views,
    incoming: &[crate::context::Event],
    pool: Option<&rayon::ThreadPool>,
    report: &mut StepReport,
) -> Result<bool, RunError> {
    let due_count = batch.nodes.iter().filter(|n| n.due == Some(now_ms)).count();
    if due_count == 0 {
        return Ok(false);
    }
    report.systems_run += due_count as u32;
    let started = Instant::now();

    if due_count > 1 {
        let views_ro: &crate::context::Views = views;
        if let Some(pool) = pool {
            pool.install(|| {
                batch.nodes.par_iter_mut().for_each(|node| {
                    if node.due == Some(now_ms) {
                        exec_node(node, now_ms, seed, registry, views_ro, incoming);
                    }
                });
            });
        } else {
            for node in &mut batch.nodes {
                if node.due == Some(now_ms) {
                    exec_node(node, now_ms, seed, registry, views_ro, incoming);
                }
            }
        }
    } else {
        let views_ro: &crate::context::Views = views;
        for node in &mut batch.nodes {
            if node.due == Some(now_ms) {
                exec_node(node, now_ms, seed, registry, views_ro, incoming);
            }
        }
    }

    let elapsed = started.elapsed().as_nanos() as u64;
    report.max_batch_ns = report.max_batch_ns.max(elapsed);

    for node in &mut batch.nodes {
        if node.due != Some(now_ms) {
            continue;
        }
        if node.dirty {
            node.dirty = false;
            node.revision += 1;
            if let Some(entry) = views.get_mut(node.name) {
                entry.0 = node.revision;
                entry.1 = node.system.snapshot();
            }
        }
        node.due = match node.next_wake {
            Wake::Idle => None,
            Wake::EveryTick => now_ms.checked_add(tick_ms - now_ms % tick_ms),
            Wake::At(t) => {
                if t <= now_ms {
                    return Err(RunError::InvalidWake {
                        system: node.name,
                        at: t,
                        now: now_ms,
                    });
                }
                Some(t)
            }
        };
    }
    Ok(true)
}

fn exec_node(
    node: &mut crate::system::Node,
    now_ms: u64,
    seed: u64,
    registry: &crate::Registry,
    views: &crate::context::Views,
    incoming: &[crate::context::Event],
) {
    let mut ctx = Context {
        now: now_ms,
        seed,
        registry,
        reads: &node.reads,
        views,
        incoming,
        name: node.name,
        out: &mut node.out,
        dirty: false,
    };
    let wake = node.system.tick(&mut ctx);
    node.dirty = ctx.dirty;
    node.next_wake = wake;
}

fn swap_stage_events(world: &mut World, range: std::ops::Range<usize>, now_ms: u64, tick_ms: u64) {
    let any_out = world.batches[range.clone()]
        .iter()
        .any(|b| b.nodes.iter().any(|n| !n.out.is_empty()));
    if !any_out {
        return;
    }
    expire_events(world, now_ms, tick_ms);
    let mut idx = 0usize;
    while idx < world.incoming.len() {
        if world.incoming[idx].read.load(Ordering::Relaxed) {
            world.incoming.swap_remove(idx);
            world.incoming_at.swap_remove(idx);
        } else {
            idx += 1;
        }
    }
    for b in &mut world.batches[range] {
        for node in &mut b.nodes {
            for ev in node.out.drain(..) {
                world.incoming.push(ev);
                world.incoming_at.push(now_ms);
            }
        }
    }
}

fn expire_events(world: &mut World, now_ms: u64, tick_ms: u64) {
    if world.incoming.is_empty() {
        return;
    }
    let mut idx = 0usize;
    while idx < world.incoming.len() {
        let emitted_at = world.incoming_at[idx];
        let expired = emitted_at.saturating_add(tick_ms) <= now_ms;
        if expired {
            let ev = world.incoming.swap_remove(idx);
            world.incoming_at.swap_remove(idx);
            if !ev.read.load(Ordering::Relaxed) {
                world.dropped_events += 1;
            }
        } else {
            idx += 1;
        }
    }
}
