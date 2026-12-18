//! Save-scoped research, first-item reachability and integer production conditions.
#![forbid(unsafe_code)]

mod alloc;
pub mod bootstrap;
mod codec;
pub mod culture;
pub mod gate;
pub mod graph;
mod layers;
mod parse;
pub mod progress;
pub mod source;

pub use alloc::TimedStep;
pub use bootstrap::{reach, Reach, Recipe};
pub use codec::DecodeError;
pub use culture::{Vat, CAP_T2, DOUBLE_MS, HALVE_MS, NEED, START};
pub use gate::{judge, Device, Face, Need, Verdict};
pub use graph::{Compute, DoneSet, GraphError, Research, ResearchGraph};
pub use progress::{BenchInput, Job, Lab, LabStep, Pause, QueueError};
pub use source::{Chamber, Rod};
