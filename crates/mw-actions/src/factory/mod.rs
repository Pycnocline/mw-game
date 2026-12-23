//! 工厂窗口操作：往机器放入物品、给发电机加燃料、从机器取走成品。
//!
//! 与 [`crate::life`] 同一做法：[`FactoryViews`] / [`FactoryStages`] / [`FactoryPlans`] 组合基础的
//! `BaseViews` / `BaseStages` / `BasePlans`，再加工厂域，不动基础操作的类型与操作表。
//! 宿主调 [`run_factory`]，通过后先写交接日志，再提交 [`FactoryStages`] 里的玩家域与工厂域差量。
//!
//! 操作表：检查顺序 工厂、玩家，应用顺序 工厂、玩家，普通搬运白名单为空，改写单件附加数据时核对旧键消耗与新键生成。
//! 工厂域先把件数按机器空位（放入、加燃料）或输出口库存（取走）截断，再按玩家一侧的现有量截断；
//! 玩家域只做同一个件数，所以机器一侧的 `Place::Machine` 行与背包一侧的行恰好对冲。
//! 取走时背包放不下整条拒绝，不做部分搬运。
//!
//! 回执：首字节 17，其后实际件数（`u32`）与提交后的工厂修订（`u64`），均为小端。

mod cover;
mod frequency;
mod held;
mod request;
mod run;
mod specimen;
mod stages;
mod upgrade;
mod views;
mod web;

pub use cover::is_cover_spec;
pub use frequency::check_frequency_chest;
pub use mw_mod_factory::{
    decode_bind, machine_tier, tier_name, FactoryOp, Kind, BIND_KEY, PROGRAM_KEY, SPECIMEN_REQUEST,
};
pub use request::FactoryRequest;
pub use run::{is_remote_order, run_factory, FACTORY};
pub use stages::{FactoryPlans, FactoryStages};
pub use views::FactoryViews;
pub use web::{run_factory_web, web_allows};

/// 是否为仅限已核对盘片或内部重放的整盘程序。普通管件设置入口须拒绝这类文本。
pub fn is_disk_program(spec: &str) -> bool {
    spec.strip_prefix("base:")
        .unwrap_or(spec)
        .starts_with(mw_mod_factory::PROGRAM_MAGIC)
}

/// 只有手持同频袋和远程下单分支不需要地形快照。
/// 手持物、身份、频码、绑定和距离仍由各自的动作核对。
pub fn without_terrain(kind: Kind, pos: [i32; 3], spec: &str) -> bool {
    is_remote_order(kind, spec)
        || (kind == Kind::Configure
            && pos == mw_mod_factory::frequency::HAND
            && spec.starts_with("freq:"))
}
