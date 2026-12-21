//! Shared rules for game traits, environmental gates and whole-item yields.
//! The caller owns the clock, input sequence, world and inventory transactions.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod accum;
mod bank;
pub mod bio_breeding_genome;
pub mod bio_gene_industry;
pub mod bio_genetics_lab;
mod codec;
mod conditions;
mod env;
mod genome;
mod inherit;
mod inject;
mod mutate;
mod roll;
mod schema;
mod space;

pub use accum::*;
pub use bank::*;
pub use codec::*;
pub use conditions::*;
pub use env::*;
pub use genome::*;
pub use inherit::*;
pub use inject::*;
pub use mutate::*;
pub use roll::*;
pub use schema::*;
pub use space::*;
