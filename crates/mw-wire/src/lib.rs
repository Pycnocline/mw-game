//! Bounded, canonical messages. Revision tracking is independent of local chunk edits.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod chunks;
mod codec;
mod entities;
mod frame;
mod receiver;
mod table;
pub use chunks::*;
pub use entities::*;
pub use frame::*;
pub use receiver::*;
pub use table::*;

#[derive(Debug, PartialEq, Eq)]
pub enum WireError {
    Truncated,
    BadMagic,
    BadVersion(u16),
    BadKind(u8),
    TooLarge(usize),
    BadCrc,
    BadVarint,
    BadPalette,
    BadRun,
    TableGap { have: u32, base: u32 },
}
