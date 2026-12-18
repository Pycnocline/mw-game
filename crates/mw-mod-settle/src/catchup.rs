//! 带预算的离线世界追帧、稳态周期跳过及等价性兜底回退适配器。

use mw_runtime::{RunError, World};
use mw_settle::{fast_forward, Note, Policy, Progress, SettleError, Settleable, SteadyRun};

/// 为特定世界状态证明并执行可跳过稳态周期的接口。
pub trait SteadyOracle {
    /// 若当前世界在 `now_ms` 处于已证明的周期稳态，则返回周期长度与最大可跳过周期数。
    fn steady_run(&self, _world: &World, _now_ms: u64) -> Option<SteadyRun> {
        None
    }

    /// 尝试一次性跳过 `cycles` 个完整周期。无法保证完全等价时返回 `false`，
    /// 适配器将自动回退至逐事件推进。
    fn skip_steady(&mut self, _world: &mut World, _run: SteadyRun, _cycles: u64) -> bool {
        false
    }
}

/// 默认稳态判定器：始终使用逐事件精确推进。
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSteady;

impl SteadyOracle for NoSteady {}

/// 仅接受底座为当前完整世界证明的稳态，由每个参与系统独立给出批量结果。
#[derive(Clone, Copy, Debug, Default)]
pub struct RuntimeSteady;

impl SteadyOracle for RuntimeSteady {
    fn steady_run(&self, world: &World, now_ms: u64) -> Option<SteadyRun> {
        if world.now_ms() != now_ms {
            return None;
        }
        let span = world.steady_span()?;
        Some(SteadyRun {
            period_ms: span.period_ms,
            max_cycles: span.max_cycles,
        })
    }

    fn skip_steady(&mut self, world: &mut World, run: SteadyRun, cycles: u64) -> bool {
        run.period_ms
            .checked_mul(cycles)
            .is_some_and(|ms| world.skip_steady(ms))
    }
}

/// 将 [`World`] 适配为 [`Settleable`] 的离线追帧桥梁。
pub struct WorldCatchUp<'a, O: SteadyOracle = NoSteady> {
    world: &'a mut World,
    oracle: O,
    notes: Vec<Note>,
    error: Option<RunError>,
    steady_jumps: u64,
    fallback_steps: u64,
    // 单步调用驱动时，准备阶段拒绝的跳算只能消耗一次普通事件。
    single_step: bool,
}

impl<'a, O: SteadyOracle> WorldCatchUp<'a, O> {
    /// 为目标世界与稳态判定器构造追帧适配器。
    pub fn new(world: &'a mut World, oracle: O) -> Self {
        Self {
            world,
            oracle,
            notes: Vec::new(),
            error: None,
            steady_jumps: 0,
            fallback_steps: 0,
            single_step: false,
        }
    }

    /// 附加一条结算期间产生的通知。
    pub fn push_note(&mut self, note: Note) {
        self.notes.push(note);
    }

    /// 已成功执行的稳态跳跃次数。
    pub fn steady_jumps(&self) -> u64 {
        self.steady_jumps
    }

    /// 因无法证明等价而回退到逐事件推进的次数。
    pub fn fallback_steps(&self) -> u64 {
        self.fallback_steps
    }

    /// 取出推进期间记录的运行时错误（若有）。
    pub fn take_error(&mut self) -> Option<RunError> {
        self.error.take()
    }
}

impl<O: SteadyOracle> Settleable for WorldCatchUp<'_, O> {
    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.world.next_wake_ms().filter(|&t| t > now_ms)
    }

    fn advance_to(&mut self, to_ms: u64) {
        if self.error.is_some() || to_ms <= self.world.now_ms() {
            return;
        }
        let delta = to_ms - self.world.now_ms();
        if let Err(err) = self.world.advance(delta) {
            self.error = Some(err);
        }
    }

    fn drain_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    fn steady_run(&self, now_ms: u64) -> Option<SteadyRun> {
        self.oracle.steady_run(self.world, now_ms)
    }

    fn skip_steady(&mut self, run: SteadyRun, cycles: u64) {
        if self.error.is_some() || cycles == 0 {
            return;
        }
        if self.oracle.skip_steady(self.world, run, cycles) {
            self.steady_jumps += 1;
            return;
        }
        let Some(mut delta) = run.period_ms.checked_mul(cycles) else {
            self.error = Some(RunError::ClockOverflow);
            return;
        };
        if self.single_step {
            let now = self.world.now_ms();
            if let Some(next) = self.next_event_ms(now) {
                delta = delta.min(next - now);
            }
        }
        if let Err(err) = self.world.advance(delta) {
            self.error = Some(err);
        } else {
            self.fallback_steps += 1;
        }
    }
}

/// 一次带预算追帧的返回摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatchUpOutcome {
    /// 已达时刻、本轮步数与是否追平目标时刻。
    pub progress: Progress,
    /// 是否超过 `Policy::max_settle_ms` 上限而进入休眠截断。
    pub dormant: bool,
    /// 本次执行稳态跳步的次数。
    pub steady_jumps: u64,
    /// 本次回退到逐事件推进的次数。
    pub fallback_steps: u64,
}

/// 追帧过程中发生的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatchUpError {
    /// 调度器返回非法或停滞唤醒。
    Settle(SettleError),
    /// 底座推进期间报错。
    Run(RunError),
}

/// 按 `policy` 与步数 `budget` 追平离线 [`World`] 状态至 `to_ms`。
pub fn catch_up_world<O: SteadyOracle>(
    world: &mut World,
    policy: Policy,
    last_active_ms: u64,
    to_ms: u64,
    budget: u32,
    oracle: O,
) -> Result<CatchUpOutcome, CatchUpError> {
    let from_ms = world.now_ms();
    let (target_ms, dormant) = policy.settle_target(last_active_ms, to_ms);
    let mut adapter = WorldCatchUp::new(world, oracle);
    // 规则库的 skip_steady 没有返回值，驱动器会假定整段已经执行。各系统
    // 仍可能在准备阶段拒绝，故按单步预算调用，并以底座实际提交的时钟为准。
    adapter.single_step = true;
    let mut progress = Progress {
        reached_ms: from_ms,
        done: from_ms >= target_ms,
        steps: 0,
    };
    while !progress.done && progress.steps < budget {
        let at_ms = progress.reached_ms;
        fast_forward(&mut adapter, at_ms, target_ms, 1).map_err(CatchUpError::Settle)?;
        if let Some(err) = adapter.take_error() {
            return Err(CatchUpError::Run(err));
        }
        progress.reached_ms = adapter.world.now_ms();
        if progress.reached_ms <= at_ms {
            return Err(CatchUpError::Settle(SettleError::Stuck { at_ms }));
        }
        progress.steps += 1;
        progress.done = progress.reached_ms >= target_ms;
    }
    Ok(CatchUpOutcome {
        progress,
        dormant,
        steady_jumps: adapter.steady_jumps(),
        fallback_steps: adapter.fallback_steps(),
    })
}
