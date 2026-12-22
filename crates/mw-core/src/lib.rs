//! Shared industrial definitions. One integer time axis, measured in game milliseconds.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod i18n;
pub mod names;

/// Fixed-duration M0 recipe. Each operation transforms a whole batch one-for-one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    pub press_batch_ms: u64,
    pub transport_ms: u64,
    pub assembly_batch_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    pub units: u64,
    pub batch_units: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerCommand {
    pub at_ms: u64,
    pub seq: u64,
    pub powered: bool,
}

/// An estimate reflects the present state only, even when more commands are scheduled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    At(u64),
    PressPowerOff,
}

/// Quantities are pieces, including the two in-process counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    pub at_ms: u64,
    pub pressing: u64,
    pub press_progress_ms: u64,
    pub press_powered: bool,
    pub pressed: u64,
    pub in_transit: u64,
    pub waiting: u64,
    pub assembling: u64,
    pub delivered: u64,
    pub delivery: Delivery,
}
