//! 世界环境状态（模拟时钟、太阳偏移、昼夜长度、天气标识）的存档持久化域。

use crate::state::Persist;
use mw_world::environment::Environment;

/// 世界环境在 [`crate::StateStore`] 中的固定域名。
pub const ENVIRONMENT_DOMAIN: &str = "environment";

/// 实现 [`Persist`] 的世界环境存档包装器，直接复用 [`Environment::to_bytes`] / [`Environment::from_bytes`]。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentSave(pub Environment);

impl Persist for EnvironmentSave {
    fn domain(&self) -> &'static str {
        ENVIRONMENT_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        self.0.to_bytes()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0 = Environment::from_bytes(bytes)?;
        Ok(())
    }
}
