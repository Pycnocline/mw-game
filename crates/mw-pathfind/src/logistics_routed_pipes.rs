//! Routed pipes group (`logistics-routed-pipes`): the route node and its
//! four modules (receive, supply, maintain, desk).
//!
//! A node sits on a pipe segment facing one container and holds at most two
//! modules. It only turns container state into requests, offers and room;
//! picking routes and moving cargo stay with the callers, which can feed the
//! results to [`crate::supply`]. Integer arithmetic only.

use crate::supply::{Sink, Source};

/// Modules one route node takes.
pub const MODULE_SLOTS: usize = 2;

/// A module that goes into a route node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Module {
    /// Accepts `item`, or any item when `None`; higher priority wins.
    Receive {
        /// Wanted item, `None` for any.
        item: Option<u32>,
        /// Higher is served first.
        priority: u32,
    },
    /// Offers container contents to requests.
    Supply {
        /// Items on offer; an empty list offers every item.
        whitelist: Vec<u32>,
        /// Amount of each item kept back from every offer.
        reserve: u32,
    },
    /// Keeps `target` of `item` in the container.
    Maintain {
        /// Item to keep stocked.
        item: u32,
        /// Wanted amount.
        target: u32,
    },
    /// Lets a player place an order.
    Desk,
}

/// A wish for `count` of `item`, from a maintain module or a desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// Wanted item.
    pub item: u32,
    /// Wanted amount.
    pub count: u32,
}

/// The node has both slots in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotsFull;

/// A route node facing one container.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteNode {
    /// Stable node id, used as the sink or source id.
    pub id: u32,
    modules: Vec<Module>,
}

impl RouteNode {
    /// An empty node.
    pub fn new(id: u32) -> Self {
        Self {
            id,
            modules: Vec::new(),
        }
    }

    /// Plugs a module in; the third one is refused.
    pub fn insert(&mut self, module: Module) -> Result<(), SlotsFull> {
        if self.modules.len() >= MODULE_SLOTS {
            return Err(SlotsFull);
        }
        self.modules.push(module);
        Ok(())
    }

    /// Modules in plug-in order.
    pub fn modules(&self) -> &[Module] {
        &self.modules
    }

    /// Best receive priority for `item`, `None` when nothing accepts it.
    pub fn receive_priority(&self, item: u32) -> Option<u32> {
        self.modules
            .iter()
            .filter_map(|m| match m {
                Module::Receive { item: i, priority } if i.is_none_or(|i| i == item) => {
                    Some(*priority)
                }
                _ => None,
            })
            .max()
    }

    /// This node as a sink for `item`. `room` is free space in the container,
    /// `in_flight` is what is already on its way; both are counted by the caller.
    pub fn sink(&self, item: u32, room: u32, in_flight: u32, cost: u64) -> Option<Sink> {
        Some(Sink {
            id: self.id,
            priority: self.receive_priority(item)?,
            cost,
            room,
            in_flight,
        })
    }

    /// This node as a source of `item`: `have` in the container, `committed`
    /// already promised to other requests. `None` when no supply module lists it.
    pub fn source(&self, item: u32, have: u32, committed: u32, cost: u64) -> Option<Source> {
        let reserve = self
            .modules
            .iter()
            .filter_map(|m| match m {
                Module::Supply { whitelist, reserve }
                    if whitelist.is_empty() || whitelist.contains(&item) =>
                {
                    Some(*reserve)
                }
                _ => None,
            })
            .min()?;
        Some(Source {
            id: self.id,
            cost,
            have,
            reserve,
            committed,
        })
    }

    /// Top-up requests of the maintain modules. `have` and `in_flight` look
    /// an item up; only the shortfall after in-transit cargo is requested.
    pub fn maintain_requests(
        &self,
        have: &dyn Fn(u32) -> u32,
        in_flight: &dyn Fn(u32) -> u32,
    ) -> Vec<Request> {
        self.modules
            .iter()
            .filter_map(|m| match m {
                Module::Maintain { item, target } => {
                    let count =
                        crate::supply::maintain_request(*target, have(*item), in_flight(*item));
                    (count > 0).then_some(Request { item: *item, count })
                }
                _ => None,
            })
            .collect()
    }

    /// A desk order. Needs a desk module and a positive count.
    pub fn desk_order(&self, item: u32, count: u32) -> Option<Request> {
        let has_desk = self.modules.contains(&Module::Desk);
        (has_desk && count > 0).then_some(Request { item, count })
    }
}
