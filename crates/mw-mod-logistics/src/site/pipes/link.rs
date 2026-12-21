//! 一条直链的线：按各格档位和口径配出分段。
use super::*;

impl Pipes {
    pub(super) fn link_for(&self, run: &Run, factory: &Factory) -> Option<ItemLink> {
        let now_ms = factory.plant.now_ms();
        let segs = run
            .chain
            .tiers
            .iter()
            .zip(&run.chain.wide)
            .map(|(&t, &wide)| {
                let m = Material {
                    class: Class::Metal,
                    tier: u32::from(t),
                };
                TierRules.item_segment(m, if wide { Size::Wide } else { Size::Standard })
            })
            .collect();
        Some(ItemLink {
            line: Line::new(segs),
            pump: self.pump_for(run, now_ms),
            motor: self.motor_for(run, factory).map(|(m, _)| m),
            src: run.faces.0.clone(),
            dst: run.faces.1.clone(),
        })
    }
}
