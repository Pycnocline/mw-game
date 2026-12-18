use crate::{Ctx, Done, JobKind, JobSpec, LabRules, Order, StallReason, SubmitErr};
use mw_genome::{KeyedRoller, Space};
use std::collections::VecDeque;

pub trait LabIo {
    fn power_w(&self) -> u32;
    fn space(&self) -> &dyn Space;
    fn take(&mut self, item: &str, micro: u32) -> bool;
    /// Optional preflight for devices with more than one consumable.
    fn available(&self, _item: &str) -> Option<u32> {
        None
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabReport {
    pub done: Vec<(u64, Done)>,
    pub power_ms: u64,
    pub stall: Option<StallReason>,
    pub byproducts: Vec<(u64, String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lab {
    pub(crate) kind: JobKind,
    pub(crate) id: u64,
    pub(crate) seed: u64,
    pub(crate) max_queue: u32,
    pub(crate) queue: VecDeque<Order>,
    pub(crate) schema: Option<mw_genome::Schema>,
    pub(crate) result: Option<Done>,
    pub(crate) at: u64,
    pub(crate) serial: u64,
    pub(crate) step: u32,
    pub(crate) paid: usize,
    pub(crate) remaining: u64,
}

impl Lab {
    pub fn new(kind: JobKind, id: u64, seed: u64, max_queue: u32) -> Self {
        Self {
            kind,
            id,
            seed,
            max_queue,
            queue: VecDeque::new(),
            schema: None,
            result: None,
            at: 0,
            serial: 0,
            step: 0,
            paid: 0,
            remaining: 0,
        }
    }
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    pub fn submit(&mut self, o: Order, c: &Ctx) -> Result<(), SubmitErr> {
        if o.kind() != self.kind || self.schema.as_ref().is_some_and(|s| s != c.schema) {
            return Err(SubmitErr::WrongDevice);
        }
        if self.queued() >= self.max_queue as usize {
            return Err(SubmitErr::QueueFull);
        }
        o.validate(c)?;
        self.schema.get_or_insert_with(|| c.schema.clone());
        self.queue.push_back(o);
        Ok(())
    }

    fn start(&mut self, spec: &JobSpec, c: &Ctx, io: &mut dyn LabIo) -> Result<(), StallReason> {
        if self.schema.as_ref() != Some(c.schema) {
            return Err(StallReason::NoIndividual);
        }
        let order = &self.queue[0];
        let pending = spec
            .inputs
            .get(self.paid..)
            .ok_or(StallReason::NoIndividual)?;
        for (item, need) in pending {
            if let Some(have) = io.available(item) {
                if have < *need {
                    return Err(StallReason::Supply {
                        item: item.clone(),
                        missing: need - have,
                    });
                }
            }
        }
        if self.result.is_none() {
            let mut need = vec![(order.output(), 1)];
            need.extend(spec.byproducts.iter().map(|(id, n)| (id.as_str(), *n)));
            if let Some((item, missing)) = io.space().short_by(&need).into_iter().next() {
                return Err(StallReason::Space { item, missing });
            }
        }
        let prepared = if self.result.is_none() {
            let roller = KeyedRoller {
                seed: self.seed,
                subject: self.id,
                event: self.serial,
            };
            Some(
                order
                    .prepare(c, roller)
                    .map_err(|_| StallReason::NoIndividual)?,
            )
        } else {
            None
        };
        // Older hosts expose only take(). Remember all successfully escrowed
        // inputs so a failed later take can be retried without a second charge.
        for (item, n) in pending {
            if !io.take(item, *n) {
                return Err(StallReason::Supply {
                    item: item.clone(),
                    missing: *n,
                });
            }
            self.paid += 1;
        }
        if let Some(done) = prepared {
            self.result = Some(done);
            self.serial = self.serial.wrapping_add(1);
        }
        self.remaining = spec.duration_ms;
        Ok(())
    }

    pub fn advance_to(
        &mut self,
        now_ms: u64,
        r: &LabRules,
        c: &Ctx,
        io: &mut dyn LabIo,
    ) -> LabReport {
        let mut report = LabReport::default();
        if now_ms < self.at {
            return report;
        }
        let Some(spec) = r.specs.iter().find(|v| v.kind == self.kind) else {
            self.at = now_ms;
            report.stall = Some(StallReason::NoIndividual);
            return report;
        };
        while !self.queue.is_empty() {
            let have = io.power_w();
            if have < spec.power_w {
                report.stall = Some(StallReason::Power {
                    have,
                    need: spec.power_w,
                });
                break;
            }
            if self.remaining == 0 {
                if let Err(reason) = self.start(spec, c, io) {
                    report.stall = Some(reason);
                    break;
                }
            }
            let elapsed = self.remaining.min(now_ms - self.at);
            self.at += elapsed;
            self.remaining -= elapsed;
            report.power_ms = report
                .power_ms
                .saturating_add(elapsed.saturating_mul(u64::from(spec.power_w)));
            if self.remaining != 0 {
                break;
            }
            self.paid = 0;
            self.step += 1;
            if self.step >= spec.steps {
                report.done.push((self.at, self.result.take().unwrap()));
                report.byproducts.extend(
                    spec.byproducts
                        .iter()
                        .map(|(k, n)| (self.at, k.clone(), *n)),
                );
                self.queue.pop_front();
                if self.queue.is_empty() {
                    self.schema = None;
                }
                self.step = 0;
            }
        }
        self.at = now_ms;
        report
    }
}
