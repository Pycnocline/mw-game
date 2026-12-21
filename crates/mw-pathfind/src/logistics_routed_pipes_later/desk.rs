//! Hand-held orderer, desk block and the dispatch ledger.

use crate::logistics_routed_pipes::Request;
use std::collections::BTreeMap;

/// Ledger window: ten minutes of game time.
pub const LEDGER_WINDOW_MS: u64 = 600_000;

/// Why an order was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderError {
    /// The orderer is not bound to a desk.
    NotBound,
    /// The player is in another zone than the desk.
    OtherZone,
    /// The player may not use the desk.
    NoPermission,
    /// The count is zero or the item is not listed.
    BadOrder,
}

/// Hand-held orderer bound to one desk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteOrderer {
    desk: Option<(u32, u32)>,
}

impl RemoteOrderer {
    /// Binds to desk `desk_id` standing in `zone`.
    pub fn bind(&mut self, desk_id: u32, zone: u32) {
        self.desk = Some((desk_id, zone));
    }

    /// Orders from the bound desk. Valid in the desk's zone only, with the
    /// same permission rule as the desk; the request then goes through the
    /// normal supply planning, which keeps reserves and commitments.
    pub fn order(
        &self,
        player_zone: u32,
        permitted: bool,
        item: u32,
        count: u32,
    ) -> Result<(u32, Request), OrderError> {
        let (desk, zone) = self.desk.ok_or(OrderError::NotBound)?;
        if zone != player_zone {
            return Err(OrderError::OtherZone);
        }
        if !permitted {
            return Err(OrderError::NoPermission);
        }
        if count == 0 {
            return Err(OrderError::BadOrder);
        }
        Ok((desk, Request { item, count }))
    }
}

/// The desk block: lists everything the network can supply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeskBlock {
    listed: BTreeMap<u32, u32>,
}

impl DeskBlock {
    /// Refreshes the list from `(item, available)` pairs; repeats add up and
    /// kinds with nothing available are left out.
    pub fn refresh(&mut self, offers: &[(u32, u32)]) {
        self.listed.clear();
        for (item, n) in offers {
            *self.listed.entry(*item).or_default() += n;
        }
        self.listed.retain(|_, n| *n > 0);
    }

    /// Listed items in ascending item order.
    pub fn list(&self) -> Vec<(u32, u32)> {
        self.listed.iter().map(|(i, n)| (*i, *n)).collect()
    }

    /// Items whose name contains `query`, ignoring case; an empty query lists all.
    pub fn search(&self, name_of: &dyn Fn(u32) -> String, query: &str) -> Vec<(u32, u32)> {
        let q = query.to_lowercase();
        self.list()
            .into_iter()
            .filter(|(i, _)| name_of(*i).to_lowercase().contains(&q))
            .collect()
    }

    /// An order for a listed item; same rule as the desk module.
    pub fn order(&self, item: u32, count: u32) -> Option<Request> {
        (count > 0 && self.listed.contains_key(&item)).then_some(Request { item, count })
    }
}

/// Why cargo found no home; shown sorted by how often it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Failure {
    /// No receiver wants the item.
    NoReceiver,
    /// Receivers are full.
    ReceiversFull,
    /// No supplier has the item.
    NoSupply,
    /// No path.
    NoRoute,
}

/// One entry of the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Items sent from the node.
    Sent(u32),
    /// Items received at the node.
    Received(u32),
    /// A delivery failed.
    Failed(Failure),
}

/// Per-node totals over the window plus the live values the caller sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeStats {
    /// Items sent in the window.
    pub sent: u32,
    /// Items received in the window.
    pub received: u32,
    /// Items on their way now.
    pub in_flight: u32,
    /// Items reserved now.
    pub reserved: u32,
}

/// Records what nodes did over the last ten minutes of game time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    events: Vec<(u64, u32, Event)>,
    live: BTreeMap<u32, (u32, u32)>,
}

impl Ledger {
    /// Records `event` for `node` at `at_ms`.
    pub fn record(&mut self, at_ms: u64, node: u32, event: Event) {
        self.events.push((at_ms, node, event));
    }

    /// Sets the live in-flight and reserved amounts of `node`.
    pub fn set_live(&mut self, node: u32, in_flight: u32, reserved: u32) {
        self.live.insert(node, (in_flight, reserved));
    }

    fn recent(&self, now_ms: u64) -> impl Iterator<Item = &(u64, u32, Event)> {
        self.events
            .iter()
            .filter(move |e| e.0 <= now_ms && now_ms - e.0 < LEDGER_WINDOW_MS)
    }

    /// Drops entries that left the window.
    pub fn prune(&mut self, now_ms: u64) {
        self.events
            .retain(|e| e.0 > now_ms || now_ms - e.0 < LEDGER_WINDOW_MS);
    }

    /// Totals for `node` at `now_ms`.
    pub fn stats(&self, node: u32, now_ms: u64) -> NodeStats {
        let (in_flight, reserved) = self.live.get(&node).copied().unwrap_or_default();
        let mut s = NodeStats {
            in_flight,
            reserved,
            ..NodeStats::default()
        };
        for (_, _, e) in self.recent(now_ms).filter(|e| e.1 == node) {
            match e {
                Event::Sent(c) => s.sent += c,
                Event::Received(c) => s.received += c,
                Event::Failed(_) => {}
            }
        }
        s
    }

    /// Failure reasons in the window, most frequent first; ties by reason.
    pub fn failure_table(&self, now_ms: u64) -> Vec<(Failure, u32)> {
        let mut counts: BTreeMap<Failure, u32> = BTreeMap::new();
        for (_, _, e) in self.recent(now_ms) {
            if let Event::Failed(f) = e {
                *counts.entry(*f).or_default() += 1;
            }
        }
        let mut table: Vec<_> = counts.into_iter().collect();
        table.sort_by_key(|(f, n)| (std::cmp::Reverse(*n), *f));
        table
    }
}
