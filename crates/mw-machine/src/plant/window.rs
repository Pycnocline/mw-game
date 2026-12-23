//! 单槽机器可连续续批的证明。首批已扣料和预留的部分不得再次记账。
use crate::{Machine, Mode, Recipe};
use mw_power::LoadReq;

pub(super) struct Request {
    pub load: LoadReq,
    pub running: bool,
    pub cycle: Cycle,
    pub first_ms: u64,
    pub boundary_ms: u64,
}

fn items(recipe: &Recipe) -> Option<(u32, u32, u32, u32)> {
    let ([(input, take)], [(output, give)]) = (recipe.inputs.as_slice(), recipe.outputs.as_slice())
    else {
        return None;
    };
    (*take > 0 && *give > 0 && recipe.fluids == Default::default())
        .then_some((*input, *take, *output, *give))
}

impl Machine {
    // None 表示不能独立推进，Some(None) 表示没有用电请求。
    pub(super) fn request_window(&self, id: usize) -> Option<Option<Request>> {
        if self.slots != 1
            || self.bulk != 1
            || self.gate.is_some()
            || self.warmup_ms > 0
            || self.warm_half_ms > 0
            || self.world_input.is_some()
            || self.controlled
            || !self.tanks_in.is_empty()
            || !self.tanks_out.is_empty()
            || self.batches.len() > 1
        {
            return None;
        }
        let Some(order) = self.order.as_ref() else {
            return self.batches.is_empty().then_some(None);
        };
        let recipe = &order.recipe;
        let (input, take, output, give) = items(recipe)?;
        let mode = recipe.modes[order.mode];
        if mode.power == 0 || self.tier < recipe.min_tier {
            return None;
        }
        let available = order
            .remaining
            .min(u64::from(self.input.count(input) / take))
            .min(u64::from(self.output.space(output) / give));
        let starts = available.min(u64::MAX - self.next_seq);
        let (first_ms, renewals) = if let Some(batch) = self.batches.iter().next() {
            if batch.mode != mode
                || batch.min_tier != recipe.min_tier
                || batch.recipe_id != recipe.id
                || batch.inputs != recipe.inputs
                || batch.outputs != recipe.outputs
                || !batch.fluid_in.is_empty()
                || !batch.fluid_out.is_empty()
                || batch.progress_ms >= mode.duration_ms
                || batch.seq.checked_add(1)? != self.next_seq
                || self.output.reserved(output) != give
            {
                return None;
            }
            (mode.duration_ms - batch.progress_ms, starts)
        } else if available > 0 {
            (
                if starts == 0 { 0 } else { mode.duration_ms },
                starts.saturating_sub(1),
            )
        } else {
            return Some(None);
        };
        // A saturated horizon means no earlier boundary in representable game time.
        let boundary_ms = first_ms.saturating_add(mode.duration_ms.saturating_mul(renewals));
        Some(Some(Request {
            load: self.load(id, mode, recipe.min_tier),
            running: !self.batches.is_empty(),
            cycle: Cycle {
                mode,
                first_ms,
                input: (input, take),
                output: (output, give),
            },
            first_ms,
            boundary_ms,
        }))
    }

    // For identical recipes and phases the arithmetic is done once per interval.
    pub(super) fn advance_window(&mut self, dt: u64, boundary: bool, shared: Option<Delta>) {
        let Some(batch) = self.batches.iter().next() else {
            return;
        };
        let step = shared.unwrap_or_else(|| {
            Cycle {
                mode: batch.mode,
                first_ms: batch.mode.duration_ms - batch.progress_ms,
                input: batch.inputs[0],
                output: batch.outputs[0],
            }
            .step(dt, boundary)
        });
        self.apply_step(step);
    }

    pub(super) fn apply_step(&mut self, step: Delta) {
        let (seq, progress) = self.batches.clock();
        self.energy_used += step.energy;
        *progress = step.progress;
        if step.renewals > 0 {
            self.input.extract(step.input.0, step.input.1);
            self.output.insert(step.output.0, step.output.1);
            self.order.as_mut().expect("verified order").remaining -= step.renewals;
            self.next_seq += step.renewals;
            *seq += step.renewals;
        }
        if step.finish {
            self.output.commit(step.output.0, step.reserved);
            self.batches.clear();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Cycle {
    mode: Mode,
    first_ms: u64,
    input: (u32, u32),
    output: (u32, u32),
}

#[derive(Clone, Copy)]
pub(super) struct Delta {
    pub(super) mode: Mode,
    pub(super) energy: u64,
    pub(super) progress: u64,
    pub(super) renewals: u64,
    pub(super) take: u32,
    pub(super) input: (u32, u32),
    pub(super) output: (u32, u32),
    pub(super) reserved: u32,
    finish: bool,
}

impl Cycle {
    pub(super) fn items(self) -> (u32, u32) {
        (self.input.0, self.output.0)
    }

    // At a boundary the last completion must release its slot before reallocation.
    pub(super) fn step(&mut self, dt: u64, boundary: bool) -> Delta {
        let duration = self.mode.duration_ms;
        let (completed, progress) = if dt < self.first_ms {
            (0, duration - (self.first_ms - dt))
        } else {
            let elapsed = dt - self.first_ms;
            (1 + elapsed / duration, elapsed % duration)
        };
        self.first_ms = duration - progress;
        let finish = boundary && completed > 0 && progress == 0;
        let renewals = completed - u64::from(finish);
        // Stock and free capacity bounded both products when the window was proved.
        Delta {
            mode: self.mode,
            take: self.input.1,
            energy: dt * self.mode.power,
            progress,
            renewals,
            finish,
            input: (self.input.0, self.input.1 * renewals as u32),
            output: (self.output.0, self.output.1 * renewals as u32),
            reserved: self.output.1,
        }
    }
}
