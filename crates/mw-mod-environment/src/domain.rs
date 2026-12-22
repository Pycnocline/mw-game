//! `Domain` 实现：推进、设时、冻结、设天气、跳夜。

use crate::{EnvironmentRead, EnvironmentStage, ENVIRONMENT_ID};
use mw_runtime::{Checked, Domain, Ledger, Pin, Reject, Scope};
use mw_world::environment::Environment;

/// 环境操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// 推进模拟时钟到 `until_ms`（宿主给的全局毫秒），跨天气窗口时确定性换天气。
    /// 切段推进与一次推进结果相同；不得倒退。
    Advance {
        /// 目标毫秒。
        until_ms: u64,
    },
    /// 把视觉昼夜相位调到 `phase_ms`（`0..day_length_ms`），只改太阳偏移。
    SetTime {
        /// 目标相位毫秒。
        phase_ms: u64,
    },
    /// 冻结或恢复昼夜流逝：冻结时 `Advance` 仍推进 `sim_ms` 与天气，但相位保持。
    FreezeDaylight(bool),
    /// 显式设天气，标识须已登记。
    SetWeather(String),
    /// 睡眠跳夜：仅在夜晚或天气允许入睡时成功，只把相位推到下一次日出，
    /// 不改 `sim_ms`，也不快进熔炉、生物或工业。全员入睡与床有效由编排层校验。
    SkipNight,
}

/// 环境意图，`expect_rev` 为请求带的整域预期修订，`None` 不核对。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    /// 操作。
    pub op: Op,
    /// 预期修订。
    pub expect_rev: Option<u64>,
}

/// 环境域。视图是 `dyn EnvironmentRead`，差量是 [`EnvironmentStage`]。
pub struct EnvironmentDomain;

/// 在 `env` 上试运行操作，返回新环境与新冻结标志；失败给固定说明。
fn run(
    view: &dyn EnvironmentRead,
    mut env: Environment,
    frozen: bool,
    op: &Op,
) -> Result<(Environment, bool), &'static str> {
    let mut frozen = frozen;
    match op {
        Op::Advance { until_ms } => {
            if *until_ms < env.sim_ms() {
                return Err("时间不能倒退");
            }
            let phase = env.phase_ms();
            env.advance_to(*until_ms, view.seed(), view.weather());
            if frozen {
                env.set_time_of_day(phase);
            }
        }
        Op::SetTime { phase_ms } => {
            if *phase_ms >= view.env().view(view.weather()).day_length_ms {
                return Err("相位超出昼夜长度");
            }
            env.set_time_of_day(*phase_ms);
        }
        Op::FreezeDaylight(f) => frozen = *f,
        Op::SetWeather(id) => env
            .set_weather(id, view.weather())
            .map_err(|_| "未知天气标识")?,
        Op::SkipNight => {
            env.try_sleep_to_dawn(view.weather())?;
        }
    }
    Ok((env, frozen))
}

/// 视图叠加已暂存差量后的当前环境与冻结标志。
fn effective(view: &dyn EnvironmentRead, stage: &EnvironmentStage) -> (Environment, bool) {
    (
        stage.overlay(view.env()),
        stage.frozen.unwrap_or_else(|| view.frozen()),
    )
}

impl Domain for EnvironmentDomain {
    const ID: &'static str = ENVIRONMENT_ID;
    type Intent = Intent;
    type Plan = Op;
    type View = dyn EnvironmentRead;
    type Stage = EnvironmentStage;

    fn check(view: &dyn EnvironmentRead, intent: &Intent) -> Result<Checked<Op>, Reject> {
        let scope = Scope::whole(ENVIRONMENT_ID);
        let rev = view.rev();
        if let Some(expected) = intent.expect_rev.filter(|&e| e != rev) {
            return Err(Reject::Stale {
                scope,
                expected,
                actual: rev,
            });
        }
        run(view, view.env().clone(), view.frozen(), &intent.op).map_err(Reject::Invalid)?;
        let pin = Pin { scope, rev };
        Ok(Checked {
            plan: intent.op.clone(),
            reads: vec![pin],
            writes: vec![pin],
            ledger: Ledger::default(),
        })
    }

    fn apply(
        view: &dyn EnvironmentRead,
        stage: &mut EnvironmentStage,
        plan: &Op,
    ) -> Result<(), Reject> {
        let (env, frozen) = effective(view, stage);
        let (env, frozen) = run(view, env, frozen, plan).map_err(Reject::Invalid)?;
        match plan {
            Op::Advance { .. } => {
                stage.sim_ms = Some(env.sim_ms());
                stage.solar_offset_ms = Some(env.solar_offset_ms());
                stage.weather = Some(env.weather().to_owned());
            }
            Op::SetTime { .. } => stage.solar_offset_ms = Some(env.solar_offset_ms()),
            Op::SkipNight => {
                stage.solar_offset_ms = Some(env.solar_offset_ms());
                stage.weather = Some(env.weather().to_owned());
                stage.weather_hold_until_ms = Some(env.weather_hold_until_ms());
            }
            Op::FreezeDaylight(_) => stage.frozen = Some(frozen),
            Op::SetWeather(_) => {
                stage.weather = Some(env.weather().to_owned());
                stage.weather_hold_until_ms = Some(env.weather_hold_until_ms());
            }
        }
        Ok(())
    }
}
