use crate::{pack::valid_slots, Slot, WearError, WearState};
use serde::{Deserialize, Serialize};
pub const EXPED_SLOTS: usize = 24;
pub const TANK_ML: u32 = 8000;
pub const REFUEL_ML: u32 = 1000;
pub const GRID_SIDE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Liquid {
    Water,
    Fuel,
    Coolant,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expedition {
    pub slots: [Slot; EXPED_SLOTS],
    tanks: [Option<(Liquid, u32)>; 2],
    owner: u64,
}
impl WearState for Expedition {
    fn valid(&self) -> bool {
        valid_slots(&self.slots)
            && self
                .tanks
                .iter()
                .flatten()
                .all(|(_, n)| (1..=TANK_ML).contains(n))
    }
}
impl Expedition {
    pub fn new(owner: u64) -> Self {
        Self {
            slots: Default::default(),
            tanks: [None; 2],
            owner,
        }
    }
    pub fn tank(&self, tank: usize) -> Option<(Liquid, u32)> {
        self.tanks.get(tank).copied().flatten()
    }
    pub fn fill(&mut self, tank: usize, liq: Liquid, ml: u32) -> Result<u32, WearError> {
        let slot = self
            .tanks
            .get_mut(tank)
            .ok_or(WearError::NotAllowed("无此储罐"))?;
        let (kind, n) = slot.unwrap_or((liq, 0));
        if kind != liq {
            return Err(WearError::NotAllowed("一罐一种液体"));
        }
        let added = ml.min(TANK_ML - n);
        if added > 0 {
            *slot = Some((liq, n + added));
        }
        Ok(added)
    }
    pub fn refuel(&mut self, tank: usize) -> Result<u32, WearError> {
        let slot = self
            .tanks
            .get_mut(tank)
            .ok_or(WearError::NotAllowed("无此储罐"))?;
        let Some((Liquid::Fuel, ml)) = *slot else {
            return Err(WearError::Empty("燃油不足"));
        };
        let left = ml
            .checked_sub(REFUEL_ML)
            .ok_or(WearError::Empty("燃油不足"))?;
        *slot = (left > 0).then_some((Liquid::Fuel, left));
        Ok(REFUEL_ML)
    }
    pub fn can_open(&self, who: u64) -> bool {
        who == self.owner
    }
    pub fn hand_craft_only(is_machine_recipe: bool) -> bool {
        !is_machine_recipe
    }
}
