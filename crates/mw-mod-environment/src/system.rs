//! 运行时系统与模块 `base:environment`：状态经 `command_as` 提交差量。

use crate::{commit, EnvironmentStage, EnvironmentState, ENVIRONMENT_ID};
use mw_runtime::{BuildError, Builder, Context, Module, Stage, System, Wake};
use mw_world::environment::{Environment, EnvironmentView, WeatherRegistry};

/// 可跨线程读取的快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentSnapshot {
    /// 整域修订。
    pub rev: u64,
    /// 昼夜是否冻结。
    pub frozen: bool,
    /// 环境只读视图。
    pub view: EnvironmentView,
}

/// 环境域系统。没有自驱动逻辑，时钟由 `Advance` 命令带入。
pub struct EnvironmentSystem {
    state: EnvironmentState,
}

impl EnvironmentSystem {
    /// 以已有状态构造。
    pub fn new(state: EnvironmentState) -> Self {
        Self { state }
    }

    /// 只读状态。
    pub fn state(&self) -> &EnvironmentState {
        &self.state
    }
}

impl System for EnvironmentSystem {
    type Snapshot = EnvironmentSnapshot;

    fn name(&self) -> &'static str {
        ENVIRONMENT_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, _ctx: &mut Context<'_>) -> Wake {
        Wake::Idle
    }

    /// 载荷是 [`EnvironmentStage`] 的编码；回执输出是新整域修订（`u64` 小端）。
    fn command_as(
        &mut self,
        _player: u64,
        _now_ms: u64,
        payload: &[u8],
    ) -> Result<Vec<u8>, String> {
        let stage = <EnvironmentStage as mw_runtime::action::Stage>::decode(payload)?;
        commit(&mut self.state, &stage);
        Ok(self.state.rev.to_le_bytes().to_vec())
    }

    fn snapshot(&self) -> EnvironmentSnapshot {
        EnvironmentSnapshot {
            rev: self.state.rev,
            frozen: self.state.frozen,
            view: self.state.env.view(&self.state.weather),
        }
    }

    fn save(&self) -> Vec<u8> {
        self.state.env.to_bytes()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的环境系统版本 {version}"));
        }
        let env = Environment::from_bytes(bytes)?;
        Ok(Self::new(EnvironmentState::new(
            env,
            self.state.weather.clone(),
            self.state.seed,
        )))
    }
}

/// 把环境域系统接入世界底座的模块。
#[derive(Clone, Debug)]
pub struct EnvironmentModule {
    day_length_ms: u64,
    weather: WeatherRegistry,
    seed: u64,
}

impl EnvironmentModule {
    /// 给定昼夜长度、天气注册表与世界种子。
    pub fn new(day_length_ms: u64, weather: WeatherRegistry, seed: u64) -> Self {
        Self {
            day_length_ms,
            weather,
            seed,
        }
    }
}

impl Module for EnvironmentModule {
    fn id(&self) -> &'static str {
        ENVIRONMENT_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let env = Environment::new(self.day_length_ms).map_err(BuildError::Invalid)?;
        let state = EnvironmentState::new(env, self.weather.clone(), self.seed);
        b.system(EnvironmentSystem::new(state))
    }
}
