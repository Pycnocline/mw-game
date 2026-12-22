//! 村庄经济的规则：村民的行当与岗位、货单、每日限量与价格。
//!
//! 本包只算账：不认识方块、背包、生物和窗口。工分记在 [`VillageState`] 里。
//! 宿主先用 [`Ledger::quote`] 得到一笔交易要收什么、给什么、工分怎么变，
//! 确认背包和余额都够之后一起落账，再调用 [`Ledger::commit`]。
//! 时间只用游戏日，同样的输入得到同样的结果。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod ledger;
mod offer;
mod resident;
mod state;

pub use ledger::{Ledger, Quote, TradeError};
pub use offer::{CatalogError, Gate, Offer, OfferBook, Side, OFFERS_JSON};
pub use resident::{Post, Profession, Resident};
pub use state::{Member, VillageState, DOMAIN};

/// 村民的生物种类名。单机与服务端登记同一个。
pub const VILLAGER_KIND: &str = "base:villager";
/// 邀请村民住下的物品。
pub const INVITE_ITEM: &str = "village_invite";

/// 按背包里的金属判断玩家走到了哪个时代（游戏里还没有时代记录）。
pub fn era_of(has: impl Fn(&str) -> bool) -> u8 {
    let any = |keys: &[&str]| keys.iter().any(|k| has(k));
    if any(&["iron_ingot", "iron_pick", "iron_axe", "iron_shovel"]) {
        2
    } else if any(&["bronze_pick", "bronze_axe", "bronze_shovel", "copper_ingot"]) {
        1
    } else {
        0
    }
}
