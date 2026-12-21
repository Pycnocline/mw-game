//! 一条直链的线：按各格档位和口径配出分段。
use super::*;

impl Pipes {
    pub(super) fn link_for(&self, run: &Run, now_ms: u64) -> Option<ItemLink> {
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
            motor: None,
            src: run.faces.0.clone(),
            dst: run.faces.1.clone(),
        })
    }
}
