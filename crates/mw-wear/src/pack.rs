use crate::{WearError, WearState};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BagTier {
    Cloth,
    Leather,
    Reinforced,
}
pub fn bag_slots(t: BagTier) -> u32 {
    match t {
        BagTier::Cloth => 9,
        BagTier::Leather => 18,
        BagTier::Reinforced => 36,
    }
}
pub const FILTER_MAX_KINDS: usize = 9;
pub fn can_nest(inner_is_bag_or_expedition: bool) -> bool {
    !inner_is_bag_or_expedition
}
pub fn upgrade(from: BagTier, to: BagTier, contents: u32) -> Result<(), WearError> {
    if bag_slots(from) >= bag_slots(to) {
        return Err(WearError::NotAllowed("只能升级背包"));
    }
    if contents > bag_slots(to) {
        return Err(WearError::Full);
    }
    Ok(())
}
pub type Slot = Option<(String, u32)>;
pub(crate) fn valid_slots(slots: &[Slot]) -> bool {
    slots
        .iter()
        .flatten()
        .all(|(id, n)| !id.is_empty() && *n > 0)
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bag {
    pub tier: BagTier,
    pub slots: Vec<Slot>,
    pub filter: Vec<String>,
}
impl WearState for Bag {
    fn valid(&self) -> bool {
        self.slots.len() == bag_slots(self.tier) as usize
            && valid_slots(&self.slots)
            && self.filter.len() <= FILTER_MAX_KINDS
            && self
                .filter
                .iter()
                .enumerate()
                .all(|(i, k)| !k.is_empty() && !self.filter[..i].contains(k))
    }
}
impl Bag {
    pub fn new(tier: BagTier) -> Self {
        Self {
            tier,
            slots: vec![None; bag_slots(tier) as usize],
            filter: vec![],
        }
    }
    pub fn upgrade(&mut self, to: BagTier) -> Result<(), WearError> {
        if !self.valid() {
            return Err(WearError::NotAllowed("背包数据无效"));
        }
        upgrade(self.tier, to, self.slots.iter().flatten().count() as u32)?;
        self.slots.resize(bag_slots(to) as usize, None);
        self.tier = to;
        Ok(())
    }
    pub fn set_filter(&mut self, kinds: &[String]) -> Result<(), WearError> {
        let mut unique = Vec::new();
        for k in kinds {
            if k.is_empty() {
                return Err(WearError::NotAllowed("物品标识为空"));
            }
            if unique.contains(k) {
                continue;
            }
            if unique.len() == FILTER_MAX_KINDS {
                return Err(WearError::TooMany);
            }
            unique.push(k.clone());
        }
        self.filter = unique;
        Ok(())
    }
    /// The host must check can_nest using its item registry before admission.
    pub fn absorb(&mut self, item: &str, qty: u32, stack_max: u32) -> (u32, u32) {
        if stack_max == 0 || !self.filter.iter().any(|s| s == item) {
            return (0, qty);
        }
        let mut left = qty;
        for (id, n) in self.slots.iter_mut().flatten() {
            if id != item {
                continue;
            }
            let add = left.min(stack_max.saturating_sub(*n));
            *n += add;
            left -= add;
        }
        for slot in &mut self.slots {
            if left == 0 {
                break;
            }
            if slot.is_none() {
                let add = left.min(stack_max);
                *slot = Some((item.into(), add));
                left -= add;
            }
        }
        (qty - left, left)
    }
}
