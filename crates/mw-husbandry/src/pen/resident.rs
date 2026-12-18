use super::*;

impl Resident {
    pub(super) fn adult(&self) -> bool {
        !matches!(self.phase, Phase::Young | Phase::Pregnant)
    }
    fn start(&mut self, d: &AnimalDef, t: &mut Trough, out: &dyn Space) -> Result<(), PenStall> {
        let have = t.0.get(&d.feed_item).copied().unwrap_or(0);
        if have < d.feed_micro {
            return Err(PenStall::Feed {
                missing_micro: d.feed_micro - have,
            });
        }
        let need: Vec<_> = d
            .products
            .iter()
            .filter_map(|(item, rate)| {
                let n = self
                    .accs
                    .get(item)
                    .copied()
                    .unwrap_or_default()
                    .peek(*rate, 100, 1);
                (n > 0).then_some((item.as_str(), n))
            })
            .collect();
        let short = out.short_by(&need);
        if !short.is_empty() {
            return Err(PenStall::Space(short));
        }
        *t.0.entry(d.feed_item.clone()).or_default() -= d.feed_micro;
        Ok(())
    }

    pub(super) fn step(
        &mut self,
        at_ms: u64,
        d: &AnimalDef,
        t: &mut Trough,
        percent: u32,
        out: &dyn Space,
        events: &mut Vec<PenEvent>,
    ) {
        let species = self.species;
        match self.phase {
            Phase::Pregnant => {
                events.push(PenEvent::Born { at_ms, species });
                self.phase = Phase::Young;
                self.due = at_ms.saturating_add(d.juvenile_ms);
                return;
            }
            Phase::Young => events.push(PenEvent::Matured { at_ms, species }),
            Phase::Running => {
                for (item, rate) in &d.products {
                    let n = self
                        .accs
                        .entry(item.clone())
                        .or_default()
                        .add(*rate, 100, 1);
                    if n > 0 {
                        events.push(PenEvent::Produced {
                            at_ms,
                            item: item.clone(),
                            n,
                        });
                    }
                }
            }
            _ => (),
        }
        if d.products.is_empty() {
            self.phase = Phase::Idle;
            return;
        }
        let percent = u64::from(percent);
        let duration = (d.cycle_ms / 100)
            .saturating_mul(percent)
            .saturating_add((d.cycle_ms % 100 * percent).div_ceil(100))
            .max(1);
        let Some(next) = at_ms.checked_add(duration) else {
            self.phase = Phase::Idle;
            return;
        };
        if let Err(why) = self.start(d, t, out) {
            if self.phase != Phase::Paused {
                events.push(PenEvent::Paused {
                    at_ms,
                    species,
                    why,
                });
            }
            self.phase = Phase::Paused;
        } else {
            self.phase = Phase::Running;
            self.due = next;
        }
    }
}
