//! 一个制作任务：预留的原料、待发批次、在加工中的批次。

use std::collections::{BTreeMap, BTreeSet};

use crate::card::{Card, CardBook, CardId, MachineId};
use crate::plan::{Claims, Plan, Res};
use crate::processor::Processor;

pub type JobId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Done,
    Cancelled,
}

/// 回流凭据。用任务、批次和输出序号匹配，不依赖同名物品的到达顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Receipt {
    pub job: JobId,
    pub batch: u64,
    pub output: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub batch: u64,
    pub card: CardId,
    pub machine: Option<MachineId>,
    pub start: u64,
    pub due: u64,
}

#[derive(Clone, Debug)]
pub struct Pending {
    pub card: CardId,
    pub left: u64,
    pub depth: u32,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: JobId,
    pub state: State,
    pub processor: Processor,
    pub pending: Vec<Pending>,
    /// 暂存里的原料、中间品与成品。
    pub pool: BTreeMap<Res, u64>,
    pub flights: Vec<Flight>,
    pub next_batch: u64,
}

impl Job {
    pub fn new(id: JobId, plan: &Plan, processor: Processor) -> Self {
        let mut pending: Vec<Pending> = plan
            .steps
            .iter()
            .map(|s| Pending {
                card: s.card,
                left: s.batches,
                depth: s.depth,
            })
            .collect();
        // 从深到浅，同深度按卡编号。
        pending.sort_by_key(|p| (std::cmp::Reverse(p.depth), p.card));
        Self {
            id,
            state: State::Running,
            processor,
            pending,
            pool: plan.used.clone(),
            flights: Vec::new(),
            next_batch: 0,
        }
    }

    fn has_inputs(&self, card: &Card) -> bool {
        card.inputs
            .iter()
            .all(|i| self.pool.get(&(i.medium, i.key)).copied().unwrap_or(0) >= i.qty)
    }

    /// 在 `now` 时刻尽量发批次。`busy` 是此刻被占用的机器，发出后立即加入。
    pub fn issue(&mut self, now: u64, book: &CardBook, busy: &mut BTreeSet<MachineId>) {
        self.issue_ready(now, book, busy, None, &mut Vec::new());
    }

    /// `blocked` 收下原料和并行位都够、只因占用而没发出的机器。除了这些机器空出来，
    /// 只有本任务自己的批次回流才可能让它再发新批次。
    pub(crate) fn issue_ready(
        &mut self,
        now: u64,
        book: &CardBook,
        busy: &mut BTreeSet<MachineId>,
        mut claims: Option<&mut Claims>,
        blocked: &mut Vec<MachineId>,
    ) {
        if self.state != State::Running {
            return;
        }
        for idx in 0..self.pending.len() {
            while self.pending[idx].left > 0
                && (self.flights.len() as u32) < self.processor.parallel
            {
                let Some(card) = book.get(self.pending[idx].card) else {
                    break;
                };
                if !self.has_inputs(card) {
                    break;
                }
                if let Some(m) = card.machine.filter(|m| busy.contains(m)) {
                    blocked.push(m);
                    break;
                }
                let Some(due) = now.checked_add(card.duration_ms) else {
                    break;
                };
                let Some(next) = self.next_batch.checked_add(1) else {
                    break;
                };
                if claims.as_mut().is_some_and(|c| !c.consume(card)) {
                    break;
                }
                for i in &card.inputs {
                    *self.pool.get_mut(&(i.medium, i.key)).unwrap() -= i.qty;
                }
                if let Some(m) = card.machine {
                    busy.insert(m);
                }
                let batch = self.next_batch;
                self.next_batch = next;
                self.pending[idx].left -= 1;
                self.flights.push(Flight {
                    batch,
                    card: card.id,
                    machine: card.machine,
                    start: now,
                    due,
                });
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.pending.iter().all(|p| p.left == 0) && self.flights.is_empty()
    }
}
