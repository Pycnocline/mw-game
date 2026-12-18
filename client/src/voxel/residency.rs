//! Which logical textures are resident in which GPU slots. This is pure
//! bookkeeping with no GPU types: the renderer asks for a slot, and gets back
//! the slot plus the logical id it evicted, so the caller can upload the new
//! layer and update its page table. Eviction is least-recently-used; slot 0 is
//! the reserved missing tile and is never handed out.
use std::collections::HashMap;

/// Result of [`Residency::touch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// Already resident in this slot.
    Hit(u16),
    /// Newly assigned: the caller must upload the layer. `evicted` is the id that lost the slot.
    Miss { slot: u16, evicted: Option<u32> },
}

#[derive(Debug)]
pub struct Residency {
    capacity: u16,
    clock: u64,
    /// logical id -> (slot, last-use tick)
    map: HashMap<u32, (u16, u64)>,
    free: Vec<u16>,
}

impl Residency {
    /// `capacity` counts every slot including the reserved slot 0, so at least 2.
    pub fn new(capacity: u16) -> Self {
        assert!(capacity >= 2, "need slot 0 plus one usable slot");
        Self {
            capacity,
            clock: 0,
            map: HashMap::new(),
            free: (1..capacity).rev().collect(),
        }
    }

    pub fn capacity(&self) -> u16 {
        self.capacity
    }

    pub fn resident(&self) -> usize {
        self.map.len()
    }

    /// Slot of a resident id without marking it used.
    pub fn peek(&self, id: u32) -> Option<u16> {
        self.map.get(&id).map(|e| e.0)
    }

    /// Marks `id` used this frame and returns its slot, assigning one if needed.
    pub fn touch(&mut self, id: u32) -> Touch {
        self.clock += 1;
        if let Some(e) = self.map.get_mut(&id) {
            e.1 = self.clock;
            return Touch::Hit(e.0);
        }
        let (slot, evicted) = match self.free.pop() {
            Some(s) => (s, None),
            None => {
                let (&victim, &(slot, _)) = self
                    .map
                    .iter()
                    .min_by_key(|(&k, &(_, t))| (t, k))
                    .expect("capacity >= 2 so a victim exists");
                self.map.remove(&victim);
                (slot, Some(victim))
            }
        };
        self.map.insert(id, (slot, self.clock));
        Touch::Miss { slot, evicted }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_free_slots_then_evicts_oldest() {
        let mut r = Residency::new(3);
        assert_eq!(
            r.touch(10),
            Touch::Miss {
                slot: 1,
                evicted: None
            }
        );
        assert_eq!(
            r.touch(20),
            Touch::Miss {
                slot: 2,
                evicted: None
            }
        );
        assert_eq!(r.touch(10), Touch::Hit(1));
        // 20 is now the least recently used.
        assert_eq!(
            r.touch(30),
            Touch::Miss {
                slot: 2,
                evicted: Some(20)
            }
        );
        assert_eq!(r.peek(20), None);
        assert_eq!(r.peek(30), Some(2));
    }

    #[test]
    fn slot_zero_is_never_assigned() {
        let mut r = Residency::new(4);
        for id in 0..50 {
            match r.touch(id) {
                Touch::Hit(s) | Touch::Miss { slot: s, .. } => {
                    assert!((1..4).contains(&s));
                }
            }
        }
        assert_eq!(r.resident(), 3);
    }

    #[test]
    fn same_sequence_gives_same_slots() {
        let run = || {
            let mut r = Residency::new(5);
            (0..40u32).map(|i| r.touch(i * 7 % 13)).collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
