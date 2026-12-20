//! In-memory protocol rules. The host owns authentication, time and durable transactions.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod client;
mod codec;
mod ledger;
mod ops;
mod rate;
mod server;
mod versions;
mod window;

pub use client::*;
pub use ledger::{LedgerConfig, Payload, Receipt, ReceiptLedger, ReceiptStats};
pub use ops::*;
pub use rate::{PlayerRateLimiter, RateConfig, RateKind};
pub use server::*;
pub use versions::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OpId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(pub u64);

/// FNV-1a for comparing requests. The authenticated caller must recompute it.
pub fn digest(bytes: &[u8]) -> Digest {
    Digest(bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    BadToken,
    Expired,
    AlreadyActive,
    NotInFlight,
    UnknownPlayer,
    BadBytes(&'static str),
    NotSecure,
    Paused,
    Exhausted,
    TimeReversed,
}
