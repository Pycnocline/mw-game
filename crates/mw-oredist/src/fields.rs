use crate::{names, Part, RegionTable, TableError};
use mw_fluidfield::{Field, FieldId, FieldMap};
use mw_worldgen::{
    fluids::{CELL, WARP},
    hash::{below, hash2},
    lattice::Layer,
    LatticeFields,
};

/// 返回非空项，未分配的千分比全部留给空田。
pub fn permilles(weights: &[Part], empty: u32) -> Vec<Part> {
    let total = u128::from(empty) + weights.iter().map(|p| u128::from(p.1)).sum::<u128>();
    weights
        .iter()
        .map(|(id, w)| (id.clone(), (u128::from(*w) * 1000 / total.max(1)) as u32))
        .collect()
}

pub fn vent_allowed(fluid: &str) -> bool {
    matches!(names::canonical(fluid), names::GAS | names::WATER)
}

#[derive(Clone, Debug)]
pub struct RegionFields {
    seed: i64,
    native: bool,
    salt: u32,
    rates: Vec<Part>,
}

impl RegionFields {
    pub fn from_table(t: &RegionTable, seed: i64) -> Result<Self, TableError> {
        t.check()?;
        let mut rates = permilles(&t.fluids.weights, t.fluids.empty);
        for (name, _) in &mut rates {
            *name = names::canonical(name).to_owned();
        }
        Ok(Self {
            seed,
            native: t.region == "home",
            salt: t.salt() + 32,
            rates,
        })
    }

    fn field_of(&self, x: i64, z: i64) -> Option<Field> {
        let draw = |slot, n| below(hash2(self.seed, self.salt + slot, x, z), n) as u32;
        let roll = draw(2, 1000);
        let mut end = 0;
        let (fluid, _) = self.rates.iter().find(|(_, w)| {
            end += w;
            roll < end
        })?;
        let (lo, hi) = names::rate(fluid)?;
        let rate = lo + draw(3, u64::from((hi - lo) / 10 + 1)) * 10;
        Some(Field {
            id: FieldId { x, z },
            fluid: fluid.clone(),
            rate,
            reserve: rate * (150 + draw(4, 451)),
        })
    }
}

impl FieldMap for RegionFields {
    fn field_at(&self, x: i64, z: i64) -> Option<Field> {
        if self.native {
            return LatticeFields::new(self.seed).field_at(x, z);
        }
        if self.rates.is_empty() {
            return None;
        }
        let cell = |coord: i64, salt| {
            let warp = Layer::new(salt, 24, WARP).sample(self.seed, x, z);
            coord.saturating_add(warp).div_euclid(CELL)
        };
        self.field_of(cell(x, self.salt), cell(z, self.salt + 1))
    }

    fn fields_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<Field> {
        if self.native {
            return LatticeFields::new(self.seed).fields_in(x0, z0, x1, z1);
        }
        let mut fields = vec![];
        if self.rates.is_empty() || x0 > x1 || z0 > z1 {
            return fields;
        }
        let range = |a: i64, b: i64| {
            a.saturating_sub(WARP).div_euclid(CELL)..=b.saturating_add(WARP).div_euclid(CELL)
        };
        for x in range(x0, x1) {
            for z in range(z0, z1) {
                fields.extend(self.field_of(x, z));
            }
        }
        fields
    }
}
