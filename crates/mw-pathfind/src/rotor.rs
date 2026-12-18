#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rotor {
    pub next: usize,
}
impl Rotor {
    pub fn pick(&mut self, len: usize, room: &dyn Fn(usize) -> bool) -> Option<usize> {
        if len == 0 {
            return None;
        }
        let mut at = self.next % len;
        for _ in 0..len {
            let next = if at + 1 == len { 0 } else { at + 1 };
            if room(at) {
                self.next = next;
                return Some(at);
            }
            at = next;
        }
        None
    }
    pub fn encode(&self) -> [u8; 8] {
        (self.next as u64).to_le_bytes()
    }
    pub fn decode(b: &[u8; 8]) -> Self {
        Self {
            next: u64::from_le_bytes(*b) as usize,
        }
    }
}
