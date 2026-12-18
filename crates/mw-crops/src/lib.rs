//! Deterministic, world-independent field and greenhouse rules.
//! Advance to an input change with the old values before applying new ones.
#![forbid(unsafe_code)]
mod codec;
mod cross;
mod greenhouse;
mod growth;
mod plot;
mod table;
mod traits;
mod wild;

pub use cross::*;
pub use greenhouse::*;
pub use plot::*;
pub use table::*;
pub use traits::*;
pub use wild::*;
