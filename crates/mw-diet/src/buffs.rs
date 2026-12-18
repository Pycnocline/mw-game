use crate::{pacing::decay, Category, NUTRIENT_CATS};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nutrients {
    pub vals: [u8; 4],
    pub(crate) acc_ms: u32,
}
impl Nutrients {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn eat(&mut self, effective_satiety: u32, cats: &[Category]) {
        let seen = NUTRIENT_CATS.map(|c| cats.contains(&c));
        let n = seen.iter().filter(|&&v| v).count() as u64;
        if n == 0 {
            return;
        }
        let gain = u64::from(effective_satiety) * 10 / n;
        for (v, yes) in self.vals.iter_mut().zip(seen) {
            if yes {
                *v = (u64::from(*v) + gain).min(100) as u8;
            }
        }
    }
    pub fn tick(&mut self, dt_ms: u64) {
        let n = decay(&mut self.acc_ms, dt_ms, 120000);
        self.vals = self.vals.map(|v| v.saturating_sub(n));
    }
    pub fn active(&self) -> Vec<&'static str> {
        let ids = [
            "base:buff_nutrient_grain",
            "base:buff_nutrient_produce",
            "base:buff_nutrient_meat",
            "base:buff_nutrient_dairy",
        ];
        let mut out: Vec<_> = self
            .vals
            .into_iter()
            .zip(ids)
            .filter_map(|(n, id)| (n >= 50).then_some(id))
            .collect();
        if out.len() == 4 {
            out.push("base:buff_nutrient_balanced");
        }
        out
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variety(pub(crate) VecDeque<String>);
impl Variety {
    pub fn eat(&mut self, dish_key: &str) {
        if self.0.len() == 12 {
            self.0.pop_front();
        }
        self.0.push_back(dish_key.into());
    }
    pub fn distinct(&self) -> u32 {
        self.0.iter().collect::<BTreeSet<_>>().len() as u32
    }
    pub fn tier(&self) -> u8 {
        match self.distinct() {
            0..=3 => 0,
            4..=6 => 1,
            7..=9 => 2,
            _ => 3,
        }
    }
    pub fn preview(&self, dish_key: &str) -> (u32, u8) {
        let mut copy = self.clone();
        copy.eat(dish_key);
        (copy.distinct(), copy.tier())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buffs {
    pub move_speed: i32,
    pub regen: i32,
    pub melee: i32,
    pub fall_damage: i32,
    pub craft: i32,
    pub mine: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DietRules {
    pub nutrients: bool,
    pub variety: bool,
}

pub fn nutrient_buffs(n: &Nutrients) -> Buffs {
    let [grain, produce, meat, dairy] = n.vals.map(|v| v >= 50);
    Buffs {
        move_speed: i32::from(grain) * 5,
        regen: i32::from(produce) * 10,
        melee: i32::from(meat) * 10,
        fall_damage: i32::from(dairy) * -20,
        craft: i32::from(grain && produce && meat && dairy) * 5,
        mine: 0,
    }
}
pub fn variety_buffs(tier: u8) -> Buffs {
    let (regen, bonus) = match tier {
        0 => (0, 0),
        1 => (10, 0),
        2 => (10, 5),
        _ => (20, 10),
    };
    Buffs {
        regen,
        craft: bonus,
        mine: bonus,
        ..Buffs::default()
    }
}
impl Buffs {
    pub fn merged(self, b: Self) -> Self {
        Self {
            move_speed: self.move_speed.saturating_add(b.move_speed),
            regen: self.regen.saturating_add(b.regen).min(30),
            melee: self.melee.saturating_add(b.melee),
            fall_damage: self.fall_damage.saturating_add(b.fall_damage),
            craft: self.craft.saturating_add(b.craft).min(15),
            mine: self.mine.saturating_add(b.mine).min(15),
        }
    }
}
pub fn combine(rules: &DietRules, n: &Nutrients, v: &Variety) -> Buffs {
    let a = if rules.nutrients {
        nutrient_buffs(n)
    } else {
        Buffs::default()
    };
    let b = if rules.variety {
        variety_buffs(v.tier())
    } else {
        Buffs::default()
    };
    a.merged(b)
}
