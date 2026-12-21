//! 工分兑换、奖励袋发放、奖杯里程碑与任务引导接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-economy`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管玩家工分账本与每日兑换限额、保底奖励袋发放与防重开启、里程碑奖杯颁发、事件发布、只读快照与二进制持久化。
//! 宿主保留调用者 0，提交 observe 事件号 贡献者 动作 物品 [数量] 和原有管理命令。
//! 玩家命令 claim 任务、buy 条目 次数、open 档位 序号、take 物品 数量、help 物品、back。
//! 收件仓为奖励交付边界。只有 take 成功后宿主才向背包发放回执中的物品。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod actions;
mod codec;
mod later;
mod later_cmds;
mod later_codec;
mod later_host;
mod persist;
mod rules;
mod rules_later;
pub use actions::PlayerView;
const CHALLENGE: &str = "base:trophy_challenge_low_energy";
mod commands;
pub mod host;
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
        let r = b.registry();
        r.kind("item");
        r.kind("quest");
        r.ids(
            "quest",
            rules::quests()
                .iter()
                .map(|q| format!("base:quest_{}", q.id)),
        )?;
        r.ids(
            "item",
            [
                "base:reward_bag_1",
                "base:reward_bag_2",
                "base:reward_bag_3",
                "base:reward_bag_4",
                "base:trophy_first_crusher",
                CHALLENGE,
            ]
            .map(String::from),
        )?;
        b.system(EconomySystem::seeded(b.seed()))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "economy",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["economy"],
    domains: &[ECONOMY_ID],
};
