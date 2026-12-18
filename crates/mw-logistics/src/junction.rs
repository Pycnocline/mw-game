//! Splitter and sorter: choose an exit for each packet.
//!
//! An exit may carry a whitelist (at most [`MAX_LIST`] items). A packet goes
//! to the exits listing its item. With no such exit it goes to exits with an
//! empty list. Among usable candidates the choice rotates, and the rotation
//! pointer is part of the saved state.

use crate::route::{Arbiter, RoundRobin};
use crate::{Blocked, ItemId};

pub const MAX_LIST: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Junction {
    lists: Vec<Vec<ItemId>>,
    pub rotation: RoundRobin,
}

impl Junction {
    /// `exits` exits, all unlisted.
    pub fn new(exits: usize) -> Self {
        Self {
            lists: vec![Vec::new(); exits],
            rotation: RoundRobin::default(),
        }
    }

    /// Sets an exit's whitelist. Returns false when the list is too long.
    pub fn set_list(&mut self, exit: usize, list: Vec<ItemId>) -> bool {
        if list.len() > MAX_LIST {
            return false;
        }
        self.lists[exit] = list;
        true
    }

    /// Picks the exit for `item`. `can_accept(exit)` says whether the next
    /// segment of that exit has room. `Err` leaves the packet where it is.
    pub fn choose(
        &mut self,
        item: ItemId,
        can_accept: &dyn Fn(usize) -> bool,
    ) -> Result<usize, Blocked> {
        let listed: Vec<u32> = (0..self.lists.len())
            .filter(|&i| self.lists[i].contains(&item))
            .map(|i| i as u32)
            .collect();
        let pool = if listed.is_empty() {
            (0..self.lists.len())
                .filter(|&i| self.lists[i].is_empty())
                .map(|i| i as u32)
                .collect()
        } else {
            listed
        };
        if pool.is_empty() {
            return Err(Blocked::NoRoute);
        }
        let ready: Vec<u32> = pool
            .into_iter()
            .filter(|&i| can_accept(i as usize))
            .collect();
        if ready.is_empty() {
            return Err(Blocked::ReceiverFull);
        }
        Ok(self.rotation.pick(&ready) as usize)
    }
}
