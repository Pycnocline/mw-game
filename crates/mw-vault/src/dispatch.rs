//! 把在加工的批次交给真实机器：整批送料，产物攒够一个输出槽再回执给引擎。
//!
//! 只认 [`Endpoints`]，单机和服务端各接各的机器。送出多少、收回多少都记在 [`Dispatch`] 里并随档保存，
//! 原料在任一时刻只在一处：引擎暂扣、机器里、或公共存储。

use std::collections::BTreeMap;

use crate::card::{Amount, Card, CardKind, MachineId};
use crate::codec::{In, Out};
use crate::engine::{Engine, Stall};
use crate::job::{JobId, Receipt, State};
use crate::vault::Stock;

/// 供料口后面的机器。
pub trait Endpoints {
    /// 机器还在不在。
    fn exists(&self, machine: MachineId) -> bool;
    /// 整批送料：全部吃得下才动，否则一点不放。失败时给出原因。
    fn feed(&mut self, machine: MachineId, inputs: &[Amount]) -> Result<(), Stall>;
    /// 从输出口取走至多 `want`，返回取到的数量。
    fn collect(&mut self, machine: MachineId, want: Amount) -> u64;
    /// 机器当前停着的原因；正常运转为 `None`。
    fn stalled(&self, machine: MachineId) -> Option<Stall>;
}

/// 一批交给机器后的进度。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Sent {
    /// 各输出槽已收回的数量。
    got: Vec<u64>,
}

#[derive(Default)]
pub struct Dispatch {
    sent: BTreeMap<(JobId, u64), Sent>,
    /// 送不进料的批次和原因，只用于界面。
    blocked: BTreeMap<(JobId, u64), Stall>,
}

impl Dispatch {
    /// 这一批是否已经送进机器。
    pub fn fed(&self, job: JobId, batch: u64) -> bool {
        self.sent.contains_key(&(job, batch))
    }

    /// 任务里没能继续的原因和机器，按批号取第一个。
    pub fn trouble(
        &self,
        engine: &Engine,
        ends: &dyn Endpoints,
        job: JobId,
    ) -> Option<(MachineId, Stall)> {
        engine
            .flights()
            .filter(|f| f.0 == job)
            .find_map(|(_, f, _)| {
                let m = f.machine?;
                let why = self.blocked.get(&(job, f.batch)).copied();
                why.or_else(|| ends.stalled(m))
                    .or_else(|| (!ends.exists(m)).then_some(Stall::Isolated))
                    .map(|w| (m, w))
            })
    }

    /// 送料、收料各走一遍。撤单的任务：没送出的批次退料，机器没了的批次放弃。
    pub fn tick(&mut self, engine: &mut Engine, ends: &mut dyn Endpoints, vault: &mut dyn Stock) {
        let work: Vec<(JobId, u64, MachineId, Card)> = engine
            .flights()
            .filter(|(_, _, c)| c.kind == CardKind::Process)
            .filter_map(|(job, f, c)| Some((job, f.batch, f.machine?, c.clone())))
            .collect();
        for (job, batch, machine, card) in work {
            let id = (job, batch);
            let cancelled = engine.job(job).is_some_and(|j| j.state == State::Cancelled);
            let fed = self.sent.contains_key(&id);
            if cancelled && (!fed || !ends.exists(machine)) {
                if engine.abort(job, batch, !fed, vault) {
                    self.forget(id);
                }
                continue;
            }
            if !fed {
                match ends.feed(machine, &card.inputs) {
                    Ok(()) => {
                        self.blocked.remove(&id);
                        let got = vec![0; card.outputs.len()];
                        self.sent.insert(id, Sent { got });
                    }
                    Err(why) => {
                        self.blocked.insert(id, why);
                    }
                }
                continue;
            }
            let Some(sent) = self.sent.get_mut(&id) else {
                continue;
            };
            let mut done = true;
            for (slot, want) in card.outputs.iter().enumerate() {
                let have = sent.got[slot];
                if have == want.qty {
                    continue;
                }
                let left = want.qty - have;
                sent.got[slot] += ends
                    .collect(machine, Amount { qty: left, ..*want })
                    .min(left);
                if sent.got[slot] == want.qty {
                    let receipt = Receipt {
                        job,
                        batch,
                        output: slot as u32,
                    };
                    let taken = engine.receive(receipt, want.medium, want.key, want.qty, vault);
                    debug_assert!(taken, "收齐的输出槽引擎应当认");
                } else {
                    done = false;
                }
            }
            if done {
                self.forget(id);
            }
        }
    }

    /// 正在占用着机器（料已送进去、产物没收齐）的机器。
    pub fn holding<'a>(&'a self, engine: &'a Engine) -> impl Iterator<Item = MachineId> + 'a {
        engine
            .flights()
            .filter(|(job, f, _)| self.fed(*job, f.batch))
            .filter_map(|(_, f, _)| f.machine)
    }

    /// 放弃已撤单任务里还挂着的批次：没送出的料退回公共存储，已在机器里的不再等。
    pub fn abandon(&mut self, engine: &mut Engine, job: JobId, vault: &mut dyn Stock) {
        let left: Vec<u64> = engine
            .flights()
            .filter(|f| f.0 == job)
            .map(|(_, f, _)| f.batch)
            .collect();
        for batch in left {
            if engine.abort(job, batch, !self.fed(job, batch), vault) {
                self.forget((job, batch));
            }
        }
    }

    fn forget(&mut self, id: (JobId, u64)) {
        self.sent.remove(&id);
        self.blocked.remove(&id);
    }

    pub fn save(&self) -> Vec<u8> {
        let mut o = Out::default();
        o.len(self.sent.len());
        for (&(job, batch), s) in &self.sent {
            o.u64(job);
            o.u64(batch);
            o.len(s.got.len());
            for &n in &s.got {
                o.u64(n);
            }
        }
        o.0
    }

    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut i = In(bytes);
        let mut d = Self::default();
        for _ in 0..i.len()? {
            let id = (i.u64()?, i.u64()?);
            let mut got = Vec::new();
            for _ in 0..i.len()? {
                got.push(i.u64()?);
            }
            d.sent.insert(id, Sent { got });
        }
        if !i.0.is_empty() {
            return Err("送料记录末尾有多余数据".into());
        }
        Ok(d)
    }
}
