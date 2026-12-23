//! What the storage-network order page shows. Gateway threads record who is
//! looking; the simulation thread collects the view only for those accounts.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// An account that has not asked for this long is no longer collected.
const IDLE: Duration = Duration::from_secs(15);
/// How often one account's view is collected.
const EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Seat {
    asked: Option<Instant>,
    built: Option<Instant>,
    view: Option<Value>,
}

/// Order views shared by the simulation thread and the gateway threads.
#[derive(Default)]
pub struct OrderBoard {
    seats: Mutex<BTreeMap<u64, Seat>>,
}

impl OrderBoard {
    fn seats(&self) -> MutexGuard<'_, BTreeMap<u64, Seat>> {
        self.seats.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The last view collected for `account`, and a note that it is looking.
    /// Before the first collection the answer has `"pending": true`.
    pub fn read(&self, account: u64) -> Value {
        let mut seats = self.seats();
        let seat = seats.entry(account).or_default();
        seat.asked = Some(Instant::now());
        seat.view
            .clone()
            .unwrap_or_else(|| json!({"pending": true, "terminals": []}))
    }

    /// Accounts that are looking and whose view is due. Call once per tick.
    pub fn wanted(&self) -> Vec<u64> {
        let now = Instant::now();
        let mut seats = self.seats();
        seats.retain(|_, s| s.asked.is_some_and(|t| now - t < IDLE));
        seats
            .iter()
            .filter(|(_, s)| s.built.is_none_or(|t| now - t >= EVERY))
            .map(|(&account, _)| account)
            .collect()
    }

    /// Stores the terminals `account` may use.
    pub fn publish(&self, account: u64, terminals: Vec<Value>) {
        if let Some(seat) = self.seats().get_mut(&account) {
            seat.built = Some(Instant::now());
            seat.view = Some(json!({ "terminals": terminals }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accounts_that_are_looking_are_collected() {
        let board = OrderBoard::default();
        assert!(board.wanted().is_empty());
        board.publish(1, vec![json!(1)]);
        assert_eq!(board.read(1)["pending"], true);
        assert_eq!(board.wanted(), [1]);
        board.publish(1, vec![json!(1)]);
        assert!(board.wanted().is_empty(), "刚收集过");
        assert_eq!(board.read(1)["terminals"], json!([1]));
        assert_eq!(board.read(2)["terminals"], json!([]), "各账户分开");
    }
}
