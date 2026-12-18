//! First-tier content: which blocks are cables, machines, generators and storage,
//! with their numbers, read from `data/tier1.json`. Machine recipes come from the
//! shared recipe table (`Process` recipes), so one recipe is written once.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod catalog;
mod content;
mod data;
pub mod shard;

pub use content::{Content, ContentError, TIER1_JSON};
pub use shard::*;
