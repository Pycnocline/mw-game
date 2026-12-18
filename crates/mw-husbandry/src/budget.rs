use crate::BeeRules;
use mw_genome::ACC_UNIT;
use std::collections::BTreeMap;

/// Four metal fragments make a share. Dividing the 100,000 contribution
/// units by 1,000 milliseconds first keeps the numerator bounded.
pub fn min_energy_per_share(
    rate_milli: u32,
    cap_items: u32,
    work_percents: &[u32],
    cycle_ms: u32,
) -> u64 {
    let mut minimum = u64::MAX;
    for &work in work_percents {
        for modules in 0..=3 {
            let contribution = u64::from(rate_milli)
                .saturating_mul(u64::from(work) + 40 * modules)
                .min(u64::from(cap_items) * ACC_UNIT);
            if contribution != 0 {
                let energy = (8 + 8 * modules) * u64::from(cycle_ms) * 400;
                minimum = minimum.min(energy.div_ceil(contribution));
            }
        }
    }
    minimum
}
impl BeeRules {
    pub fn check_budget(
        &self,
        ore_energy_per_share: &BTreeMap<String, u64>,
    ) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        for s in &self.species {
            for p in &s.products {
                let Some(metal) = &p.metal else { continue };
                let actual = min_energy_per_share(
                    p.rate_milli,
                    p.cap_items.unwrap_or(1),
                    &self.values["work"],
                    self.cycle_ms,
                );
                match ore_energy_per_share.get(metal) {
                    None => errors.push(format!("{}/{} missing comparison", s.allele, metal)),
                    Some(&min) if actual < min => {
                        errors.push(format!("{}/{} {actual} < {min}", s.allele, metal))
                    }
                    _ => (),
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub yield_n: u8,
    pub life: bool,
    pub temp: i8,
    pub humid: i8,
    pub looped: bool,
}
impl Mods {
    fn shifts(&self) -> u32 {
        u32::from(self.temp.unsigned_abs()) + u32::from(self.humid.unsigned_abs())
    }
    pub fn validate(&self) -> Result<(), String> {
        let slots =
            u32::from(self.yield_n) + u32::from(self.life) + self.shifts() + u32::from(self.looped);
        if slots > 4 || self.yield_n > 3 || self.shifts() > 2 {
            return Err("invalid hive modules".into());
        }
        Ok(())
    }
    pub fn power_w(&self) -> u32 {
        8 + 8 * u32::from(self.yield_n)
            + 4 * u32::from(self.life)
            + 6 * self.shifts()
            + 2 * u32::from(self.looped)
    }
    pub fn bonus_percent(&self) -> u32 {
        40 * u32::from(self.yield_n)
    }
}
