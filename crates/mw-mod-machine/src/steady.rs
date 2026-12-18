//! 单机单槽、固定供电、同一配方的整批跳算。最后一批收尾与所有非稳态段走规则库。
use crate::system::{build_plant, MachineEntry, MachineSystem};
use crate::POWER_SOURCE_ID;
use mw_machine::{Machine, MachineState, MachineView, Status};
use mw_runtime::{SteadyContext, SteadySpan};

struct Window {
    state: MachineState,
    span: SteadySpan,
    eta_ms: Option<u64>,
}

impl MachineSystem {
    fn window(&self, m: &Machine) -> Option<Window> {
        if self.machines.len() != 1
            || !self.furnaces.is_empty()
            || !self.racks.is_empty()
            || self.physical.is_some()
            || m.slots() != 1
            || m.status() != Status::Running
        {
            return None;
        }
        let state = m.capture();
        let [b] = state.batches.as_slice() else {
            return None;
        };
        let order = state.order.as_ref()?;
        let recipe = &order.recipe;
        let power = self.external_power.map_or(self.power_supply, |p| p.1);
        let duration = b.mode.duration_ms;
        // 切换配方或档位不会改变在制批次。跨过这个边界前必须等它正常完工。
        if b.recipe_id != recipe.id
            || b.min_tier != recipe.min_tier
            || b.min_tier > m.tier()
            || b.mode != *recipe.modes.get(order.mode)?
            || b.mode.power > power
            || b.progress_ms >= duration
            || b.seq.checked_add(1)? != state.next_seq
            || b.inputs != recipe.inputs
            || b.outputs != recipe.outputs
            || !b.fluid_in.is_empty()
            || !b.fluid_out.is_empty()
            || recipe.fluids != Default::default()
        {
            return None;
        }
        let &[(input, consume)] = b.inputs.as_slice() else {
            return None;
        };
        let &[(output, produce)] = b.outputs.as_slice() else {
            return None;
        };
        if m.output.reserved(output) != produce {
            return None;
        }
        let free = m.output.space(output).checked_div(produce)?;
        let stock = m.input.count(input).checked_div(consume)?;
        // 每个周期交货一次、再开工一次。已在制那一批的原料和预留不重复计算。
        let headroom = u64::MAX - state.energy_used;
        let per_batch = duration.checked_mul(b.mode.power)?;
        let max_cycles = order
            .remaining
            .min(u64::from(free.min(stock)))
            .min(u64::MAX - state.next_seq)
            .min(headroom.checked_div(per_batch).unwrap_or(u64::MAX));
        let eta_ms = (max_cycles == order.remaining)
            .then(|| {
                let dt = duration
                    .checked_mul(order.remaining)?
                    .checked_add(duration - b.progress_ms)?;
                if dt.checked_mul(b.mode.power)? > headroom {
                    return None;
                }
                self.now_ms.checked_add(dt)
            })
            .flatten();
        Some(Window {
            state,
            span: SteadySpan {
                period_ms: duration,
                max_cycles,
            },
            eta_ms,
        })
    }

    pub(crate) fn single_eta(&self, m: &Machine) -> Option<u64> {
        self.window(m)?.eta_ms
    }

    fn proof(&self, ctx: &SteadyContext<'_>) -> Option<Window> {
        if self.now_ms != ctx.now_ms()
            || self.plant.now_ms() != self.now_ms
            || self.plant.next_machine_id() != 1
        {
            return None;
        }
        // 直接命令改过供电、拔掉电网或仍未配电时先走正常一步。
        let source = ctx.read::<mw_power::PowerSnapshot>(POWER_SOURCE_ID)?;
        if self.external_power != Some((source.available, source.granted)) {
            return None;
        }
        let entry = self.machines.values().next()?;
        self.window(&self.plant.machine(entry.id))
    }

    pub(crate) fn production_span(&self, ctx: &SteadyContext<'_>) -> Option<SteadySpan> {
        Some(self.proof(ctx)?.span)
    }

    pub(crate) fn production_after(&self, ctx: &SteadyContext<'_>, ms: u64) -> Option<Self> {
        let Window {
            mut state, span, ..
        } = self.proof(ctx)?;
        let cycles = ms / span.period_ms;
        if cycles > span.max_cycles || ms % span.period_ms != 0 {
            return None;
        }
        let n = u32::try_from(cycles).ok()?;
        let batch = state.batches.first_mut()?;
        let (input, consume) = batch.inputs[0];
        let (output, produce) = batch.outputs[0];
        let from = state.input.iter_mut().find(|s| s.item == input)?;
        let to = state.output.iter_mut().find(|s| s.item == output)?;
        from.count = from.count.checked_sub(consume.checked_mul(n)?)?;
        to.count = to.count.checked_add(produce.checked_mul(n)?)?;
        state.order.as_mut()?.remaining -= cycles;
        state.next_seq += cycles;
        batch.seq += cycles;
        state.energy_used = state
            .energy_used
            .checked_add(ms.checked_mul(batch.mode.power)?)?;

        // 整周期后在制仍处在相同相位。先初始化空厂时钟，再装回新状态，不重跑已结算的批次。
        let mut next = Self::new(self.strategy, self.recipes.clone());
        next.now_ms = self.now_ms.checked_add(ms)?;
        next.external_power = self.external_power;
        next.power_supply = self.power_supply;
        next.structures_formed = self.structures_formed;
        next.structures_tracked = self.structures_tracked;
        next.plant = build_plant(self.strategy, self.external_power?.1, next.now_ms);
        let (&pos, entry) = self.machines.first_key_value()?;
        let mut machine = self.plant.machine(entry.id).clone();
        machine.restore(state);
        let id = next.plant.add_machine(machine);
        next.machines.insert(
            pos,
            MachineEntry {
                id,
                tier: entry.tier,
                slots: entry.slots,
                cap: entry.cap,
            },
        );
        Some(next)
    }
}
