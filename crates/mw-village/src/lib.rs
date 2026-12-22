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
