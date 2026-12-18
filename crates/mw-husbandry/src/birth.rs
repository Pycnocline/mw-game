use crate::{BeeRules, Hive, Newborn, Queen};
use mw_genome::{inherit, mutate_child, Climate, KeyedRoller, SiteView};

struct Nursery<'a> {
    site: &'a dyn SiteView,
    climate: Climate,
    consumed: Vec<(String, u32)>,
}

impl SiteView for Nursery<'_> {
    fn climate(&self) -> Climate {
        self.climate
    }
    fn block_within(&self, block: &str, radius: u8) -> bool {
        self.site.block_within(block, radius)
    }
    fn region(&self) -> &str {
        self.site.region()
    }
    fn fluid_micro(&self, fluid: &str) -> u32 {
        let used: u32 = self
            .consumed
            .iter()
            .filter(|(name, _)| name == fluid)
            .map(|(_, n)| *n)
            .sum();
        self.site.fluid_micro(fluid).saturating_sub(used)
    }
}

impl Hive {
    pub(crate) fn replace(&mut self, r: &BeeRules, site: &dyn SiteView, drones: u32) -> Newborn {
        let (q, _) = self.active.take().expect("a finishing hive has a queen");
        let mut nursery = Nursery {
            site,
            climate: site.climate().shifted(self.mods.temp, self.mods.humid),
            consumed: Vec::new(),
        };
        let mut child = || {
            let mut roller = KeyedRoller {
                seed: self.seed,
                subject: self.id,
                event: self.births,
            };
            self.births = self.births.wrapping_add(1);
            let mut g = inherit(&r.schema, &q.genome, &q.mate, &mut roller);
            let mutation = mutate_child(
                &r.schema,
                &r.mutations,
                &q.genome,
                &q.mate,
                &nursery,
                &mut roller,
                &mut g,
            );
            if let Some(cost) = mutation.fluid {
                nursery.consumed.push(cost);
            }
            g
        };
        let female = child();
        let mut males: Vec<_> = (0..drones).map(|_| child()).collect();
        let princess = if self.mods.looped {
            let next = Queen {
                genome: female,
                mate: males.remove(0),
            };
            self.insert_queen(next, r)
                .expect("inherited genomes belong to the same schema");
            None
        } else {
            Some(female)
        };
        Newborn {
            princess,
            drones: males,
            fluid_used: nursery.consumed,
        }
    }
}
