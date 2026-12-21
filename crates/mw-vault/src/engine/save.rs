//! 制作进度的存档。预留、在制和回执都写下来，读档后不丢料也不重复给。
//!
//! 全局卡册不在这里：它由摆在网络里的工艺卡重建。进行中的任务带着下单时冻结的卡。
//! 机器停机原因不存，由宿主读档后重新报告。

use std::collections::{BTreeSet, VecDeque};

use super::{Engine, Execution, Receipt, State};
use crate::card::CardBook;
use crate::codec::{In, Names, Out};
use crate::job::{Flight, Job, Pending};
use crate::media::Medium;
use crate::plan::{Claims, Request, Res};
use crate::processor::Processor;

const VERSION: u8 = 1;

fn map_out<'a>(
    o: &mut Out,
    n: usize,
    rows: impl Iterator<Item = (&'a Res, &'a u64)>,
    names: &dyn Names,
) -> Result<(), String> {
    o.len(n);
    for (&(m, k), &q) in rows {
        o.res(m, k, names)?;
        o.u64(q);
    }
    Ok(())
}

fn map_in(i: &mut In, names: &dyn Names) -> Result<Vec<(Res, u64)>, String> {
    let n = i.len()?;
    (0..n).map(|_| Ok((i.res(names)?, i.u64()?))).collect()
}

fn processor_out(o: &mut Out, p: Processor) {
    o.u32(p.parallel);
    o.u64(p.item_buffer);
    o.u64(p.fluid_buffer);
}

fn processor_in(i: &mut In) -> Result<Processor, String> {
    Ok(Processor {
        parallel: i.u32()?,
        item_buffer: i.u64()?,
        fluid_buffer: i.u64()?,
    })
}

fn job_out(o: &mut Out, job: &Job, names: &dyn Names) -> Result<(), String> {
    o.u64(job.id);
    o.u8(match job.state {
        State::Running => 0,
        State::Done => 1,
        State::Cancelled => 2,
    });
    processor_out(o, job.processor);
    o.len(job.pending.len());
    for p in &job.pending {
        o.u32(p.card);
        o.u64(p.left);
        o.u32(p.depth);
    }
    map_out(o, job.pool.len(), job.pool.iter(), names)?;
    o.len(job.flights.len());
    for f in &job.flights {
        o.u64(f.batch);
        o.u32(f.card);
        o.u8(u8::from(f.machine.is_some()));
        o.u32(f.machine.unwrap_or(0));
        o.u64(f.start);
        o.u64(f.due);
    }
    o.u64(job.next_batch);
    Ok(())
}

fn job_in(i: &mut In, names: &dyn Names) -> Result<Job, String> {
    let id = i.u64()?;
    let state = match i.u8()? {
        0 => State::Running,
        1 => State::Done,
        2 => State::Cancelled,
        _ => return Err("任务状态不认识".into()),
    };
    let processor = processor_in(i)?;
    let mut pending = Vec::new();
    for _ in 0..i.len()? {
        pending.push(Pending {
            card: i.u32()?,
            left: i.u64()?,
            depth: i.u32()?,
        });
    }
    let pool = map_in(i, names)?.into_iter().collect();
    let mut flights = Vec::new();
    for _ in 0..i.len()? {
        let batch = i.u64()?;
        let card = i.u32()?;
        let bound = i.u8()? != 0;
        let id_or_zero = i.u32()?;
        let machine = bound.then_some(id_or_zero);
        flights.push(Flight {
            batch,
            card,
            machine,
            start: i.u64()?,
            due: i.u64()?,
        });
    }
    Ok(Job {
        id,
        state,
        processor,
        pending,
        pool,
        flights,
        next_batch: i.u64()?,
    })
}

impl Engine {
    /// 写出任务、预留和回执。
    pub fn save(&self, names: &dyn Names) -> Result<Vec<u8>, String> {
        let mut o = Out::default();
        o.u8(VERSION);
        o.u64(self.now);
        o.u64(self.next_job);
        o.len(self.jobs.len());
        for job in self.jobs.values() {
            job_out(&mut o, job, names)?;
            let (_, requests, cpu) = self
                .job_ops
                .get(&job.id)
                .and_then(|op| self.ops.get(op))
                .ok_or("任务缺少操作记录")?;
            o.u64(self.job_ops[&job.id]);
            o.len(requests.len());
            for r in requests {
                o.res(r.medium, r.key, names)?;
                o.u64(r.qty);
            }
            processor_out(&mut o, *cpu);
        }
        o.len(self.ended.len());
        for &id in &self.ended {
            o.u64(id);
        }
        o.len(self.active.len());
        for (&id, exec) in &self.active {
            o.u64(id);
            let job = &self.jobs[&id];
            // 只写还用得到的卡。
            let used: BTreeSet<_> = (job.pending.iter().map(|p| p.card))
                .chain(job.flights.iter().map(|f| f.card))
                .collect();
            o.len(used.len());
            for card in used {
                o.card(exec.book.get(card).ok_or("任务缺少工艺卡")?, names)?;
            }
            exec.claims.save(&mut o, names)?;
            o.len(exec.receipts.len());
            for r in &exec.receipts {
                o.u64(r.batch);
                o.u32(r.output);
            }
            map_out(
                &mut o,
                exec.return_limit.len(),
                exec.return_limit.iter(),
                names,
            )?;
        }
        map_out(&mut o, self.overflow.len(), self.overflow.iter(), names)?;
        Ok(o.0)
    }

    /// 读回进度。`book` 是按当前网络重建的全局卡册。
    pub fn load(book: CardBook, bytes: &[u8], names: &dyn Names) -> Result<Self, String> {
        let mut i = In(bytes);
        if i.u8()? != VERSION {
            return Err("制作进度版本不认识".into());
        }
        let mut e = Engine::new(book);
        e.now = i.u64()?;
        e.next_job = i.u64()?;
        for _ in 0..i.len()? {
            let job = job_in(&mut i, names)?;
            let op = i.u64()?;
            let mut requests = Vec::new();
            for _ in 0..i.len()? {
                let (medium, key) = i.res(names)?;
                requests.push(Request {
                    medium,
                    key,
                    qty: i.u64()?,
                });
            }
            let cpu = processor_in(&mut i)?;
            e.ops.insert(op, (job.id, requests, cpu));
            e.job_ops.insert(job.id, op);
            e.jobs.insert(job.id, job);
        }
        let mut ended = VecDeque::new();
        for _ in 0..i.len()? {
            ended.push_back(i.u64()?);
        }
        e.ended = ended;
        for _ in 0..i.len()? {
            let id = i.u64()?;
            let mut cards = CardBook::new();
            for _ in 0..i.len()? {
                cards.add(i.card(names)?);
            }
            let claims = Claims::load(&mut i, names)?;
            let mut receipts = BTreeSet::new();
            for _ in 0..i.len()? {
                receipts.insert(Receipt {
                    job: id,
                    batch: i.u64()?,
                    output: i.u32()?,
                });
            }
            let return_limit: std::collections::BTreeMap<(Medium, u32), u64> =
                map_in(&mut i, names)?.into_iter().collect();
            for (&res, &n) in &return_limit {
                *e.owed.entry(res).or_default() += u128::from(n);
            }
            let job = e.jobs.get(&id).ok_or("进行中的任务没有记录")?;
            for f in &job.flights {
                if cards.get(f.card).is_none() {
                    return Err("在加工批次缺少工艺卡".into());
                }
                e.schedule.busy_mut().extend(f.machine);
                e.schedule.launch(id, f);
            }
            e.schedule.touch(id);
            e.active.insert(
                id,
                Execution {
                    book: cards,
                    claims,
                    receipts,
                    return_limit,
                    blocked: Vec::new(),
                },
            );
        }
        e.overflow = map_in(&mut i, names)?.into_iter().collect();
        if !i.0.is_empty() {
            return Err("制作进度末尾有多余数据".into());
        }
        Ok(e)
    }
}
