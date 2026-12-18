use super::{Card, CardBook, CardId, Chooser, Claims, Plan, PlanError, Request, Res, Step};
use crate::media::Medium;
use std::collections::{BTreeMap, BTreeSet};

type Counts = BTreeMap<Res, u64>;

struct Frame<'a> {
    res: Res,
    need: u64,
    batches: u64,
    card: &'a Card,
    next: usize,
}

/// 显式栈。每层只记一张卡和下个输入槽位，无论该卡需要做多少批。
pub struct Expansion<'a> {
    book: &'a CardBook,
    chooser: &'a dyn Chooser,
    stock: &'a Counts,
    requests: std::slice::Iter<'a, Request>,
    stack: Vec<Frame<'a>>,
    path: BTreeSet<Res>,
    active_cards: BTreeMap<CardId, usize>,
    surplus: Counts,
    produced: Counts,
    steps: BTreeMap<CardId, usize>,
    plan: Plan,
    claims: Claims,
    done: bool,
}

impl<'a> Expansion<'a> {
    pub fn new(
        book: &'a CardBook,
        stock: &'a Counts,
        requests: &'a [Request],
        chooser: &'a dyn Chooser,
    ) -> Self {
        let invalid = requests.is_empty();
        Self {
            book,
            chooser,
            stock,
            requests: requests.iter(),
            stack: Vec::new(),
            path: BTreeSet::new(),
            active_cards: BTreeMap::new(),
            surplus: Counts::new(),
            produced: Counts::new(),
            steps: BTreeMap::new(),
            plan: Plan {
                error: invalid.then_some(PlanError::InvalidRequest),
                ..Plan::default()
            },
            claims: Claims::default(),
            done: invalid,
        }
    }

    /// 每步访问一项需求或收束一层。返回 true 后可立即取结果。
    pub fn advance(&mut self, budget: usize) -> bool {
        for _ in 0..budget {
            if self.done {
                break;
            }
            if let Err(error) = self.visit() {
                self.plan = Plan {
                    error: Some(error),
                    ..Plan::default()
                };
                self.done = true;
            }
        }
        self.done
    }

    pub fn finish(self) -> Plan {
        self.compile().0
    }

    pub(crate) fn compile(mut self) -> (Plan, Claims, Counts) {
        while !self.advance(1024) {}
        (self.plan, self.claims, self.produced)
    }

    fn visit(&mut self) -> Result<(), PlanError> {
        if let Some(frame) = self.stack.last_mut() {
            if let Some(input) = frame.card.inputs.get(frame.next) {
                frame.next += 1;
                let qty = product(input.qty, frame.batches)?;
                let volume = match input.medium {
                    Medium::Item => &mut self.plan.volume,
                    Medium::Fluid => &mut self.plan.fluid_volume,
                };
                add(volume, qty)?;
                self.need((input.medium, input.key), qty)?;
            } else {
                self.close()?;
            }
        } else if let Some(r) = self.requests.next() {
            if r.qty == 0 {
                return Err(PlanError::InvalidRequest);
            }
            self.need((r.medium, r.key), r.qty)?;
        } else {
            // 确保任一时刻暂存里可同时容纳原料与同种产物的计数。
            for (&res, &n) in &self.plan.used {
                add(self.produced.entry(res).or_default(), n)?;
            }
            self.done = true;
        }
        Ok(())
    }

    fn need(&mut self, res: Res, qty: u64) -> Result<(), PlanError> {
        let available = self.stock.get(&res).copied().unwrap_or(0);
        let used = self.plan.used.get(&res).copied().unwrap_or(0);
        let take = (available - used).min(qty);
        if take != 0 {
            self.plan.used.insert(res, used + take);
        }
        let mut rest = qty - take;
        if let Some(spare) = self.surplus.get_mut(&res) {
            let n = (*spare).min(rest);
            *spare -= n;
            rest -= n;
        }
        if rest == 0 {
            return Ok(());
        }
        if self.path.contains(&res) {
            let cycle = self
                .stack
                .iter()
                .skip_while(|f| f.res != res)
                .map(|f| f.res.1)
                .chain([res.1])
                .collect();
            self.plan.cycles.push(cycle);
            return add(self.plan.missing.entry(res).or_default(), rest);
        }
        let makers = self.book.makers(res.0, res.1);
        let Some(id) = self.chooser.pick(res, &makers) else {
            return add(self.plan.missing.entry(res).or_default(), rest);
        };
        let card = makers
            .into_iter()
            .find(|c| c.id == id)
            .ok_or(PlanError::InvalidChoice)?;
        // 选中的卡也可能把自己的输入列为副产物。不能用尚未开工
        // 的同一张卡反过来供应自己，也不能重复放大缺口。
        if let Some(&idx) = self.active_cards.get(&id) {
            let cycle = self.stack[idx..]
                .iter()
                .map(|f| f.res.1)
                .chain([res.1, self.stack[idx].res.1])
                .collect();
            self.plan.cycles.push(cycle);
            return add(self.plan.missing.entry(res).or_default(), rest);
        }
        self.active_cards.insert(id, self.stack.len());
        let batches = rest.div_ceil(card.yield_of(res.0, res.1));
        let depth = u32::try_from(self.stack.len()).map_err(|_| PlanError::Overflow)?;
        let idx = *self.steps.entry(id).or_insert_with(|| {
            self.plan.steps.push(Step {
                card: id,
                batches: 0,
                depth,
            });
            self.plan.steps.len() - 1
        });
        let step = &mut self.plan.steps[idx];
        step.depth = step.depth.max(depth);
        add(&mut step.batches, batches)?;
        self.path.insert(res);
        self.stack.push(Frame {
            res,
            need: rest,
            batches,
            card,
            next: 0,
        });
        Ok(())
    }

    fn close(&mut self) -> Result<(), PlanError> {
        let f = self.stack.pop().unwrap();
        self.path.remove(&f.res);
        self.active_cards.remove(&f.card.id);
        self.claims.reserve(f.card, f.batches);
        // 输入展开完成后才把余量给其他分支。同种产物分多槽时只扣一次需求。
        let mut rest = f.need;
        for out in &f.card.outputs {
            let res = (out.medium, out.key);
            let made = product(out.qty, f.batches)?;
            add(self.produced.entry(res).or_default(), made)?;
            let used = if res == f.res { rest.min(made) } else { 0 };
            rest -= used;
            add(self.surplus.entry(res).or_default(), made - used)?;
        }
        Ok(())
    }
}

fn add(total: &mut u64, n: u64) -> Result<(), PlanError> {
    *total = total.checked_add(n).ok_or(PlanError::Overflow)?;
    Ok(())
}

fn product(a: u64, b: u64) -> Result<u64, PlanError> {
    a.checked_mul(b).ok_or(PlanError::Overflow)
}
