//! Independent rules for rituals. All resources and game time come from the host.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod altar;
mod cauldron;
mod data;
mod feed;
mod life;
pub mod magic_life_essence_altar;
pub mod magic_life_essence_altar_later;
pub mod magic_ritual_circles_1;
pub mod magic_ritual_circles_2;
pub mod magic_ritual_circles_later;
mod node;
mod overcharge;
mod replicate;
mod warp;

pub use altar::*;
pub use cauldron::*;
pub use data::*;
pub use feed::*;
pub use life::*;
pub use node::*;
pub use overcharge::*;
pub use replicate::*;
pub use warp::*;

pub type Vec10 = [u32; 10];
pub const RIGID: usize = 0;
pub const FLOW: usize = 1;
pub const HEAT: usize = 2;
pub const DECAY: usize = 3;
pub const TOUGH: usize = 4;
pub const CAST: usize = 5;
pub const RUST: usize = 6;
pub const STEAM: usize = 7;
pub const SILT: usize = 8;
pub const ASH: usize = 9;

#[derive(Debug, PartialEq, Eq)]
pub enum RiteError {
    Insufficient(u32),
    TierTooLow(String),
    NoCapacity,
    OverLimit(String),
    Full(String),
    Refused(String),
}
impl std::fmt::Display for RiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Insufficient(n) => write!(f, "还缺 {n}"),
            Self::NoCapacity => f.write_str("容量不足"),
            Self::TierTooLow(s) | Self::OverLimit(s) | Self::Full(s) | Self::Refused(s) => {
                f.write_str(s)
            }
        }
    }
}
fn millis(n: u32, rate: u32) -> u64 {
    if n == 0 {
        0
    } else if rate == 0 {
        u64::MAX
    } else {
        (1000 * u64::from(n)).div_ceil(rate.into())
    }
}
