//! 地址只依赖种子与建造序号。调用方为每个世界持久化递增序号。
use crate::codec::{put_string, Reader};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const MASK: u64 = (1 << 40) - 1;
const ODD: u64 = 0xb5_ad4e_ce2d;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address(pub u64);

impl Address {
    pub(crate) fn valid(self) -> bool {
        self.0 <= MASK
    }
}

/// 在 40 位空间中平移，再乘奇数。后者与 2 的幂互素，因此前 2^40 个序号无碰撞。
pub fn allocate_address(world_seed: i64, serial: u64) -> Address {
    let mut key = (world_seed as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    key = (key ^ (key >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    key = (key ^ (key >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    key ^= key >> 31;
    Address((serial.wrapping_add(key) & MASK).wrapping_mul(ODD) & MASK)
}

pub fn address_text(a: Address) -> String {
    (0..8)
        .rev()
        .map(|i| char::from(ALPHABET[((a.0 >> (5 * i)) & 31) as usize]))
        .collect()
}

pub fn parse_address(s: &str) -> Option<Address> {
    if s.len() != 8 {
        return None;
    }
    let mut id = 0;
    for b in s.bytes() {
        let slot = ALPHABET
            .iter()
            .position(|&key| key == b.to_ascii_uppercase())?;
        id = (id << 5) | slot as u64;
    }
    Some(Address(id))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookError {
    Full,
    Duplicate,
    InvalidAddress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressBook {
    capacity: u32,
    entries: Vec<(Address, String)>,
}

impl Default for AddressBook {
    fn default() -> Self {
        Self::new(12)
    }
}

impl AddressBook {
    pub fn new(capacity: u32) -> Self {
        Self {
            capacity,
            entries: vec![],
        }
    }
    pub fn entries(&self) -> &[(Address, String)] {
        &self.entries
    }
    pub fn contains(&self, a: Address) -> bool {
        self.entries.iter().any(|(addr, _)| a == *addr)
    }
    pub fn remove(&mut self, a: Address) -> bool {
        if let Some(i) = self.entries.iter().position(|(addr, _)| a == *addr) {
            self.entries.remove(i);
            true
        } else {
            false
        }
    }
    pub fn add(&mut self, a: Address, label: &str) -> Result<(), BookError> {
        if !a.valid() {
            return Err(BookError::InvalidAddress);
        }
        if self.contains(a) {
            return Err(BookError::Duplicate);
        }
        if self.entries.len() >= self.capacity as usize {
            return Err(BookError::Full);
        }
        self.entries.push((a, label.to_owned()));
        Ok(())
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.capacity.to_le_bytes());
        b.extend((self.entries.len() as u32).to_le_bytes());
        for (a, label) in &self.entries {
            b.extend(a.0.to_le_bytes());
            put_string(&mut b, label);
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let mut book = Self::new(r.u32()?);
        let n = r.u32()?;
        if n > book.capacity {
            return Err("地址簿容量不足");
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..n {
            let a = Address(r.u64()?);
            if !a.valid() || !seen.insert(a) {
                return Err("地址无效或重复");
            }
            book.entries.push((a, r.string()?));
        }
        r.end()?;
        Ok(book)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyError {
    SharingDisabled,
}
/// 单人与多人复制都消耗一份材料，是否可分享由上层策略给出。
pub fn copy_card_cost(_multiplayer: bool, shared_allowed: bool) -> Result<u32, CopyError> {
    if shared_allowed {
        Ok(1)
    } else {
        Err(CopyError::SharingDisabled)
    }
}
