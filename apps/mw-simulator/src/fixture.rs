//! Wire format for the M0 reference line. Only this layer knows about JSON.
use crate::replay::Replay;
use mw_core::{Delivery, Order, PowerCommand, Recipe, Snapshot};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    format: String,
    event_order: Vec<String>,
    order: OrderInput,
    line: LineInput,
    pub cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrderInput {
    product: String,
    units: u64,
    batch_units: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineInput {
    press_batch_ms: u64,
    transport_ms: u64,
    assembly_batch_ms: u64,
    press_parallel_batches: u64,
    assembly_parallel_batches: u64,
    input: String,
    warehouse_space: String,
    transport_capacity: String,
    initial_state: String,
    outage_scope: String,
    power_loss: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: String,
    commands: Vec<Command>,
    pub expected: Expected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    at_ms: u64,
    seq: u64,
    kind: Action,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    PressOff,
    PressOn,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expected {
    pub completed_at_ms: u64,
    pub checkpoints: Vec<Checkpoint>,
}

#[derive(Deserialize)]
pub struct Checkpoint {
    pub at_ms: u64,
    // Preserve the distinction between a missing field and an explicit null.
    #[serde(flatten)]
    pub fields: BTreeMap<String, Value>,
}

impl Fixture {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let input: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if input.format != "mw-game/order-replay/v1" {
            return Err("unsupported format, expected mw-game/order-replay/v1".into());
        }
        if input.event_order
            != [
                "complete_and_arrive",
                "apply_commands",
                "allocate_and_start",
                "observe",
            ]
        {
            return Err("unsupported event_order".into());
        }
        let line = &input.line;
        if line.press_parallel_batches != 1
            || line.assembly_parallel_batches != 1
            || line.input != "unlimited"
            || line.warehouse_space != "unlimited"
            || line.transport_capacity != "unlimited"
            || line.initial_state != "empty"
            || line.outage_scope != "press"
            || line.power_loss != "pause_and_resume"
        {
            return Err("unsupported line configuration for M0 (see RFC 0001 §2)".into());
        }
        if input.order.product.trim().is_empty() || input.cases.is_empty() {
            return Err("product and cases must not be empty".into());
        }
        let mut names = HashSet::new();
        for case in &input.cases {
            if case.name.trim().is_empty() || !names.insert(&case.name) {
                return Err("case names must be nonempty and unique".into());
            }
        }
        Ok(input)
    }

    pub fn start(&self, case: &Case) -> Result<Replay, String> {
        let order = Order {
            units: self.order.units,
            batch_units: self.order.batch_units,
        };
        let recipe = Recipe {
            press_batch_ms: self.line.press_batch_ms,
            transport_ms: self.line.transport_ms,
            assembly_batch_ms: self.line.assembly_batch_ms,
        };
        let commands = case
            .commands
            .iter()
            .map(|cmd| PowerCommand {
                at_ms: cmd.at_ms,
                seq: cmd.seq,
                powered: matches!(cmd.kind, Action::PressOn),
            })
            .collect();
        Replay::new(order, recipe, commands).map_err(|e| format!("{}: {e}", case.name))
    }
}

pub fn report(s: Snapshot) -> Value {
    let (eta, reason) = match s.delivery {
        Delivery::At(ms) => (Some(ms), None),
        Delivery::PressPowerOff => (None, Some("press_power_off")),
    };
    json!({
        "at_ms": s.at_ms, "press_powered": s.press_powered, "pressing": s.pressing,
        "press_progress_ms": s.press_progress_ms, "pressed": s.pressed,
        "in_transit": s.in_transit, "waiting": s.waiting, "assembling": s.assembling,
        "delivered": s.delivered, "eta_ms": eta, "blocked_reason": reason
    })
}
