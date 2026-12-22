//! 大蓝图的分帧建造队列：计划逐格放置，分批扣料，可暂停、续建和存盘。
#![deny(missing_docs)]

mod codec;
mod job;
mod plan;
mod queue;

pub use codec::{decode, encode, DecodeError};
pub use plan::{plan, BuildPlan};
pub use queue::{Batch, JobId, Queue, Report, Site, Status, Supply};
