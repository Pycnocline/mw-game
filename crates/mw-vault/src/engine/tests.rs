//! 随机操作序列下，事件堆与逐个扫描的参照实现每一步的任务、库存和溢出都相同。

use super::oracle::Oracle;
use super::*;
use crate::card::{Amount, Card, CardKind};
use crate::media::{Limits, Store};
use crate::plan::FirstMaker;
use crate::vault::Vault;

const ITEM: Medium = Medium::Item;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) % n
    }
}

/// 编号 0 到 3 是原料，往上的每种产物有一两张卡，输入只取更小的编号。
fn book(rng: &mut Rng, machines: u64) -> CardBook {
    let mut b = CardBook::new();
    for id in 0..14 {
        let key = 4 + id % 9;
        let inputs = (0..1 + rng.below(3))
            .map(|_| Amount::item(rng.below(u64::from(key)) as u32, 1 + rng.below(3)))
            .collect();
        let mut outputs = vec![Amount::item(key, 1 + rng.below(3))];
        if rng.below(3) == 0 {
            outputs.push(Amount::item(rng.below(13) as u32, 1 + rng.below(2)));
        }
        let machine = (rng.below(4) > 0).then(|| rng.below(machines) as u32);
        b.add(Card {
            id,
            kind: [CardKind::Process, CardKind::Assembly][usize::from(machine.is_none())],
            priority: rng.below(3) as i32,
            inputs,
            outputs,
            duration_ms: 1 + rng.below(40),
            machine,
            maybe: Vec::new(),
        });
    }
    b
}

/// 库存很小，产物常常放不下。
fn vault(rng: &mut Rng) -> Vault {
    let mut v = Vault::new();
    for id in 0..4 {
        let limits = Limits {
            kinds: 3 + rng.below(6) as u32,
            total: 200 + rng.below(4_000),
        };
        let mut d = Store::new(ITEM, limits).with_priority(rng.below(3) as i8);
        for key in 0..4 {
            d.insert(key, rng.below(limits.total / 3));
        }
        v.add_disk(id, d);
    }
    v
}

fn state(jobs: &BTreeMap<JobId, Job>, v: &Vault) -> String {
    let disks: Vec<_> = v.ids().into_iter().map(|id| v.store(id)).collect();
    format!("{jobs:?} {disks:?}")
}

fn receipts(o: &Oracle) -> Vec<(Receipt, Medium, u32, u64)> {
    let mut out = Vec::new();
    for (&job, j) in &o.jobs {
        for f in &j.flights {
            let outputs = &o.book.get(f.card).unwrap().outputs;
            out.extend(outputs.iter().enumerate().map(|(i, a)| {
                let r = Receipt {
                    job,
                    batch: f.batch,
                    output: i as u32,
                };
                (r, a.medium, a.key, a.qty)
            }));
        }
    }
    out
}

#[test]
fn every_step_matches_the_full_scan() {
    let mut finished = 0;
    let mut stalled_receipts = 0;
    for seed in 0..400 {
        let mut rng = Rng(seed);
        let machines = 1 + rng.below(6);
        let cards = book(&mut rng, machines);
        let (mut e, mut o) = (Engine::new(cards.clone()), Oracle::new(cards));
        let mut v = vault(&mut rng);
        let mut w = v.clone();
        let mut now = 0;
        for op in 0..120 {
            match rng.below(12) {
                0..=3 => {
                    let want = [Request {
                        medium: ITEM,
                        key: 4 + rng.below(9) as u32,
                        qty: 1 + rng.below(12),
                    }];
                    let cpu = Processor::from_tiers(&[4], &[1 + rng.below(3) as u8]);
                    let a = e.submit(op, &mut v, &want, &FirstMaker, cpu).ok();
                    assert_eq!(a, o.submit(&mut w, &want, &FirstMaker, cpu));
                }
                4 => {
                    let m = rng.below(machines) as u32;
                    e.stall(m, Stall::NoPower);
                    o.stall(m, Stall::NoPower);
                }
                5 | 6 => {
                    let m = rng.below(machines) as u32;
                    e.unstall(m);
                    o.unstall(m);
                }
                7 if !o.jobs.is_empty() => {
                    let id = rng.below(o.jobs.len() as u64);
                    assert_eq!(e.cancel(id, &mut v), o.cancel(id, &mut w));
                }
                8 => {
                    let all = receipts(&o);
                    if !all.is_empty() {
                        let (r, m, k, n) = all[rng.below(all.len() as u64) as usize];
                        let n = n + rng.below(2);
                        let took = e.receive(r, m, k, n, &mut v);
                        assert_eq!(took, o.receive(r, m, k, n, &mut w));
                        stalled_receipts += u32::from(took);
                    }
                }
                _ => {
                    now += rng.below(60);
                    e.advance(now, &mut v);
                    o.advance(now, &mut w);
                }
            }
            assert_eq!(state(&e.jobs, &v), state(&o.jobs, &w), "{seed} {op}");
            assert_eq!(e.overflow, o.overflow, "{seed} {op}");
        }
        finished += o.jobs.values().filter(|j| j.state == State::Done).count();
    }
    assert!(
        finished > 1_000 && stalled_receipts > 50,
        "{finished} {stalled_receipts}"
    );
}

#[test]
fn ended_jobs_and_schedules_stay_bounded() {
    let mut b = CardBook::new();
    b.add(Card {
        id: 1,
        kind: CardKind::Process,
        priority: 0,
        inputs: vec![Amount::item(1, 1)],
        outputs: vec![Amount::item(2, 1)],
        duration_ms: 5,
        machine: Some(7),
        maybe: Vec::new(),
    });
    let mut e = Engine::new(b);
    let mut v = Vault::new();
    let limits = Limits {
        kinds: 9,
        total: u64::MAX,
    };
    let mut d = Store::new(ITEM, limits);
    d.insert(1, 1 << 30);
    v.add_disk(1, d);
    let cpu = Processor::from_tiers(&[1], &[1]);
    let total = ENDED_KEPT as u64 + 500;
    for op in 0..total {
        let want = [Request {
            medium: ITEM,
            key: 2,
            qty: op + 1,
        }];
        e.submit(op, &mut v, &want, &FirstMaker, cpu).unwrap();
        e.stall(7, Stall::NoPower);
        e.advance((op + 1) * 10, &mut v);
        e.unstall(7);
        e.advance((op + 1) * 10, &mut v);
    }
    assert_eq!(v.total(ITEM, 2), total);
    for size in [e.jobs.len(), e.ops.len(), e.job_ops.len(), e.ended.len()] {
        assert_eq!(size, ENDED_KEPT);
    }
    assert!(e.active.is_empty() && e.owed.is_empty() && e.schedule.is_idle());
    assert!(e.job(0).is_none() && e.job(total - 1).is_some());
}
