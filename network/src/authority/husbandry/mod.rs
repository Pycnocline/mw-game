//! 服务端选装畜牧的接线。启用 `husbandry` 特性（默认开）时接 `on`，否则接什么都不做的 `off`，
//! 调用方不关心特性。

#[cfg(feature = "husbandry")]
mod on;
#[cfg(feature = "husbandry")]
pub(super) use on::*;

#[cfg(not(feature = "husbandry"))]
mod off;
#[cfg(not(feature = "husbandry"))]
pub(super) use off::*;
