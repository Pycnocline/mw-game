//! Shared rules for game traits, environmental gates and whole-item yields.
//! The caller owns the clock, input sequence, world and inventory transactions.
#![forbid(unsafe_code)]

mod accum;
mod bank;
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
