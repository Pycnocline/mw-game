//! 工分兑换、奖励袋发放、奖杯里程碑与任务引导接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-economy`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管玩家工分账本与每日兑换限额、保底奖励袋发放与防重开启、里程碑奖杯颁发、事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod model;
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use model::{
    AccountView, BagIssued, BagOpened, EconomySnapshot, ExchangeBought, TrophyAwarded,
};
pub use system::EconomySystem;

/// 工分、奖励袋与奖杯系统共用的稳定标识。
pub const ECONOMY_ID: &str = "base:economy";

/// 将工分兑换、奖励袋抽选与奖杯账本接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct EconomyModule;

impl Module for EconomyModule {
    fn id(&self) -> &'static str {
        ECONOMY_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(EconomySystem::empty())
    }
}
