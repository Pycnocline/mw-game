use crate::Rotor;

pub const WINDOW_MS: u64 = 1000;
pub const ITEM_QUOTA: u32 = 32;
pub const FLUID_QUOTA: u32 = 4000;
pub const MAX_EXITS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Version,
    Truncated,
    Invalid,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Exit {
    empty: bool,
    used: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanout {
    exits: Vec<Exit>,
    rotor: Rotor,
    per_window: u32,
    // All exit slots share the world-aligned epoch. Usage remains per slot.
    window: u64,
}

impl Fanout {
    pub fn new(exits: usize, per_window: u32) -> Self {
        assert!(exits <= MAX_EXITS, "at most eight tunnel exits");
        Self {
            exits: vec![Exit::default(); exits],
            rotor: Rotor::default(),
            per_window,
            window: 0,
        }
    }
    pub fn offer(&mut self, now_ms: u64, room: &dyn Fn(usize) -> bool) -> Option<usize> {
        let epoch = now_ms / WINDOW_MS;
        if epoch < self.window {
            return None;
        }
        if epoch != self.window {
            self.window = epoch;
            for place in &mut self.exits {
                place.used = 0
            }
        }
        let chosen = self.rotor.pick(self.exits.len(), &|j| {
            let slot = self.exits[j];
            !slot.empty && slot.used < self.per_window && room(j)
        })?;
        self.exits[chosen].used += 1;
        Some(chosen)
    }

    pub fn set_exit_empty(&mut self, exit: usize) {
        if let Some(slot) = self.exits.get_mut(exit) {
            slot.empty = true
        }
    }
    pub fn replace_exit(&mut self, exit: usize) {
        if let Some(slot) = self.exits.get_mut(exit) {
            slot.empty = false
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.exits.len() as u8, self.rotor.next as u8];
        b.extend(self.per_window.to_le_bytes());
        b.extend(self.window.to_le_bytes());
        for slot in &self.exits {
            b.push(slot.empty as u8);
            b.extend(slot.used.to_le_bytes())
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let (header, slots) = b.split_first_chunk::<15>().ok_or(DecodeError::Truncated)?;
        if header[0] != 1 {
            return Err(DecodeError::Version);
        }
        let n = header[1] as usize;
        let next = header[2] as usize;
        let per_window = u32::from_le_bytes(header[3..7].try_into().unwrap());
        let window = u64::from_le_bytes(header[7..].try_into().unwrap());
        if n > MAX_EXITS
            || slots.len() != n * 5
            || next >= n.max(1)
            || window > u64::MAX / WINDOW_MS
        {
            return Err(DecodeError::Invalid);
        }
        let mut out = Self::new(n, per_window);
        out.rotor.next = next;
        out.window = window;
        for (chunk, slot) in slots.chunks_exact(5).zip(&mut out.exits) {
            let used = u32::from_le_bytes(chunk[1..].try_into().unwrap());
            if chunk[0] > 1 || used > per_window {
                return Err(DecodeError::Invalid);
            }
            slot.empty = chunk[0] == 1;
            slot.used = used;
        }
        Ok(out)
    }
}
