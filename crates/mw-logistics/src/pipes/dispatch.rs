use super::{faces, Packet, Pipes, Transit};
use crate::route::{Arbiter, FastestPath, Routes};
use crate::store::ItemStore;
use crate::{Blocked, Cell, ItemId, Stack};
use std::cmp::Reverse;
use std::collections::BTreeMap;

struct Choice {
    path: Vec<Cell>,
    count: u32,
}

impl Pipes {
    /// Reserve before extracting. The requested limit also respects the first
    /// matching slot, the narrowest segment and the receiver's remaining room.
    pub fn send(&mut self, at: Cell, item: ItemId, limit: u32) -> Result<u32, Blocked> {
        if self.cargo.contains_key(&at) {
            return Err(Blocked::ReceiverFull);
        }
        let mut stack = self
            .chest(at)
            .and_then(|c| c.peek(&|i| i == item))
            .filter(|s| s.count > 0 && limit > 0)
            .ok_or(Blocked::SourceEmpty)?;
        stack.count = stack.count.min(limit);
        let mut packet = Packet {
            stack,
            origin: at,
            destination: None,
            returning: false,
            elapsed_ms: 0,
            blocked: None,
        };
        let route = self.plan(at, &mut packet, 1)?;
        let pulled = self.take(at, item, packet.stack.count);
        debug_assert_eq!(pulled, Some(packet.stack));
        self.cargo.insert(at, Transit { packet, route });
        Ok(packet.stack.count)
    }

    // Project real contents and every reservation into the same slots.
    // Empty slots cannot be promised to two different item kinds.
    pub(super) fn room(
        &self,
        at: Cell,
        stack: Stack,
        reserved: impl Iterator<Item = Stack>,
    ) -> u32 {
        let Some(mut chest) = self.chest(at).cloned() else {
            return 0;
        };
        for incoming in reserved {
            let n = chest.give(incoming);
            debug_assert_eq!(n, incoming.count);
        }
        chest.give(stack)
    }

    pub(super) fn reroute(&mut self, at: Cell) {
        let mut packet = self.cargo[&at].packet;
        let required = packet.stack.count;
        match self.plan(at, &mut packet, required) {
            Ok(route) => {
                packet.blocked = None;
                self.cargo.insert(at, Transit { packet, route });
            }
            Err(why) => self.cargo.get_mut(&at).unwrap().packet.blocked = Some(why),
        }
    }

    fn plan(&mut self, at: Cell, p: &mut Packet, required: u32) -> Result<Vec<Cell>, Blocked> {
        let routes = FastestPath {
            segments: &self.segments,
            packet: required,
        }
        .search(self, at);
        let mut path = if let Some(target) = p.destination {
            // An intermediate cut retains the reservation while disconnected.
            routes.path(target).ok_or(Blocked::NoRoute)?
        } else {
            let choices = self.receivers(p, &routes, required)?;
            let choice = self.split(choices);
            p.stack.count = choice.count;
            p.destination = choice.path.last().copied();
            choice.path
        };
        path.reverse();
        path.pop();
        Ok(path)
    }

    fn receivers(
        &self,
        p: &Packet,
        routes: &Routes,
        required: u32,
    ) -> Result<Vec<Choice>, Blocked> {
        let mut reserved = BTreeMap::<Cell, Vec<Stack>>::new();
        for (_, incoming) in self.packets() {
            if let Some(destination) = incoming.destination {
                reserved
                    .entry(destination)
                    .or_default()
                    .push(incoming.stack);
            }
        }
        let mut best = None;
        let mut choices = Vec::new();
        let mut reason = Blocked::NoRoute;
        for (&to, dock) in &self.docks {
            let priority = match (p.returning, dock.priority) {
                (true, _) if to == p.origin => 0,
                (false, Some(priority)) if to != p.origin => priority,
                _ => continue,
            };
            let Some(ms) = routes.time(to) else { continue };
            let key = (Reverse(priority), ms);
            if best.is_some_and(|old| old < key) {
                continue;
            }
            let room = self.room(to, p.stack, reserved.remove(&to).into_iter().flatten());
            if room < required {
                reason = Blocked::ReceiverFull;
                continue;
            }
            if best != Some(key) {
                choices.clear();
                best = Some(key);
            }
            let path = routes.path(to).unwrap();
            let count = path
                .iter()
                .fold(room, |n, c| n.min(self.segments[c].packet));
            choices.push(Choice { path, count });
        }
        if choices.is_empty() {
            Err(reason)
        } else {
            Ok(choices)
        }
    }

    // Choose at the actual fork, even when several destinations share a
    // trunk. A busy branch loses to an equally good free branch. If every
    // branch is busy the packet queues behind one, never skipping service.
    fn split(&mut self, mut choices: Vec<Choice>) -> Choice {
        let mut i = 0;
        while choices.len() > 1 {
            let at = choices[0].path[i];
            i += 1;
            let exits: Vec<_> = faces(at)
                .filter(|(_, c)| choices.iter().any(|r| r.path[i] == *c))
                .collect();
            if exits.len() == 1 {
                continue;
            }
            let mut ready: Vec<_> = exits
                .iter()
                .filter(|(_, c)| !self.cargo.contains_key(c))
                .map(|&(face, _)| face)
                .collect();
            if ready.is_empty() {
                ready.extend(exits.iter().map(|&(face, _)| face));
            }
            let winner = self.split.entry(at).or_default().pick(&ready);
            let (_, next) = exits.into_iter().find(|&(face, _)| face == winner).unwrap();
            choices.retain(|r| r.path[i] == next);
        }
        choices.pop().unwrap()
    }
}
