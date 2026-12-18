//! Declarative base automation. A fire is a proposed action batch. The caller
//! must submit it as the current owner through normal authorization and command
//! validation. This crate never reads or mutates the world.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod engine;
mod observation;
mod validate;

use serde::{Deserialize, Serialize};

pub use engine::Engine;
pub use observation::Observation;
pub use validate::validate;

pub const MAX_RULES_PER_BASE: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Cond {
    StockBelow { item: String, n: u64 },
    StockAbove { item: String, n: u64 },
    PowerLost,
    StoreFull { item: String },
    OrderLate { order: u64 },
    Starved { machine: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    PlaceOrder { recipe: String, qty: u32 },
    SetMachineEnabled { machine: u64, enabled: bool },
    Notify,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: u32,
    pub base: u32,
    pub owner: u64,
    pub when: Cond,
    pub then: Vec<Action>,
    pub daily_budget: u32,
    pub cooldown_ms: u64,
    pub enabled: bool,
}

pub trait Recipes {
    fn inputs(&self, recipe: &str) -> Option<Vec<String>>;
    fn outputs(&self, recipe: &str) -> Option<Vec<String>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleError {
    TooMany,
    BadCooldown,
    BadBudget,
    NoActions,
    TooManyActions,
    UnknownRecipe(String),
    Cycle(Vec<u32>),
    DuplicateId,
    InvalidState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fire {
    pub rule: u32,
    pub base: u32,
    pub owner: u64,
    pub actions: Vec<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    BudgetExhausted,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepOut {
    pub fires: Vec<Fire>,
    pub skipped: Vec<(u32, Skip)>,
}
