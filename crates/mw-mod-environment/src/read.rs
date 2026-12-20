//! 只读视图特征，`Domain::View` 即 `dyn EnvironmentRead`。

use crate::EnvironmentState;
use mw_world::environment::{Environment, WeatherRegistry};

/// 环境域的只读视图。服务端由快照适配，单机由会话借用字段适配。
pub trait EnvironmentRead {
    /// 当前环境（已含本次操作之前的提交）。
    fn env(&self) -> &Environment;
    /// 天气注册表。
    fn weather(&self) -> &WeatherRegistry;
    /// 世界种子，天气窗口抽取用。
    fn seed(&self) -> u64;
    /// 昼夜是否冻结。
    fn frozen(&self) -> bool;
    /// 整域修订。
    fn rev(&self) -> u64;
}

impl EnvironmentRead for EnvironmentState {
    fn env(&self) -> &Environment {
        &self.env
    }
    fn weather(&self) -> &WeatherRegistry {
        &self.weather
    }
    fn seed(&self) -> u64 {
        self.seed
    }
    fn frozen(&self) -> bool {
        self.frozen
    }
    fn rev(&self) -> u64 {
        self.rev
    }
}
