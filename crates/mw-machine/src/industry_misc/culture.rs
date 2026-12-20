//! Culture tank: seeding, doubling while fed, halving when supply is cut.
//! The population is a unit count; the batch yield per unit is not in the
//! design and is left to the caller.

/// No culture sample to seed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSample;

/// The culture of one tank.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Culture {
    population: u64,
}

impl Culture {
    /// Current population in units; 0 means nothing is growing.
    pub fn population(&self) -> u64 {
        self.population
    }

    /// Seeds an empty tank with one unit, taking one sample from `samples`.
    /// A tank that already holds a culture is left alone and keeps the sample.
    pub fn seed(&mut self, samples: &mut u64) -> Result<(), NoSample> {
        if self.population > 0 {
            return Ok(());
        }
        *samples = samples.checked_sub(1).ok_or(NoSample)?;
        self.population = 1;
        Ok(())
    }

    /// One growth cycle: doubles when `nutrient` covers `need` (and takes it),
    /// else halves, rounding down; a single unit that halves is gone.
    pub fn cycle(&mut self, nutrient: &mut u64, need: u64) {
        if self.population == 0 {
            return;
        }
        if *nutrient >= need {
            *nutrient -= need;
            self.population = self.population.saturating_mul(2);
        } else {
            self.population /= 2;
        }
    }
}
