//! 领域契约：跨系统操作用的通用数据与两个特征。
//!
//! 只含数据类型与 [`Domain`]、[`Stage`] 特征，不认识具体玩法。
//! 各领域包依赖本模块实现 `check` / `apply`，操作表与宿主适配在其他包。
//! 守恒账的通用求和与白名单核对见 [`Ledger::check_conservation`]。

mod conserve;
mod domain;
mod ledger;
mod place_gate;
mod reject;
mod scope;

pub use domain::{Checked, Domain, Stage};
pub use ledger::{Ledger, Place, Reason, ResKey};
pub use place_gate::{OpenGate, PlaceGate};
pub use reject::Reject;
pub use scope::{Pin, Scope, ScopeKey};

#[cfg(test)]
mod tests;
