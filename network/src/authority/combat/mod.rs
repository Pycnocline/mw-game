//! 服务端选装战斗的接线。启用 `combat` 特性（默认开）时接 `on`，否则接什么都不做的 `off`，
//! 调用方不关心特性。

#[cfg(feature = "combat")]
mod on;
#[cfg(feature = "combat")]
pub(super) use on::*;

#[cfg(not(feature = "combat"))]
mod off;
#[cfg(not(feature = "combat"))]
pub(super) use off::*;
