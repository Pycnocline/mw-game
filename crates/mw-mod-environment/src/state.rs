//! 环境状态：时间、天气、冻结标志与整域修订。

use mw_world::environment::{Environment, WeatherRegistry};

/// 一个维度实例的环境状态。冻结标志、种子与修订不入 v1 载荷。
#[derive(Clone, Debug)]
pub struct EnvironmentState {
    pub(crate) env: Environment,
    pub(crate) weather: WeatherRegistry,
    pub(crate) seed: u64,
    pub(crate) frozen: bool,
    pub(crate) rev: u64,
}

impl EnvironmentState {
    /// 以给定环境、天气注册表与世界种子构造，未冻结，修订 0。
    pub fn new(env: Environment, weather: WeatherRegistry, seed: u64) -> Self {
        Self {
            env,
            weather,
            seed,
            frozen: false,
            rev: 0,
        }
    }

    /// 底层环境。
    pub fn env(&self) -> &Environment {
        &self.env
    }

    /// 是否冻结昼夜。
    pub fn frozen(&self) -> bool {
        self.frozen
    }

    /// 整域修订，每次非空提交加一。
    pub fn rev(&self) -> u64 {
        self.rev
    }
}
