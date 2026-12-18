//! Item identifiers, stack limits and the game clock belong to the host.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod bedroll;
mod dark;
mod exped;
mod flood;
mod pack;
mod save;
pub use bedroll::*;
pub use dark::*;
pub use exped::*;
pub use flood::*;
pub use pack::*;
pub use save::WearState;

#[derive(Debug, PartialEq, Eq)]
pub enum WearError {
    Full,
    NotAllowed(&'static str),
    TooMany,
    Empty(&'static str),
    OnlyLower,
}
impl std::fmt::Display for WearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Full => "背包已满",
            Self::NotAllowed(s) | Self::Empty(s) => s,
            Self::TooMany => "最多过滤 9 种物品",
            Self::OnlyLower => "只能调暗",
        })
    }
}
