//! 服务端选装农耕的接线。启用 `farm` 特性（默认开）时接 `on`，否则接什么都不做的 `off`，
//! 调用方不关心特性。

#[cfg(feature = "farm")]
mod on;
#[cfg(feature = "farm")]
pub(super) use on::*;

#[cfg(not(feature = "farm"))]
mod off;
#[cfg(not(feature = "farm"))]
pub(super) use off::*;
