//! 计划展开：先用库存，再按选中的工艺卡补做。预览只读，不扣料、不占位。
//!
//! 首版算法放在策略接口后面，可以整体替换。

use std::collections::BTreeMap;

use crate::card::{Card, CardBook, CardId};
use crate::media::Medium;
use crate::Key;

pub type Res = (Medium, Key);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub medium: Medium,
    pub key: Key,
    pub qty: u64,
}

/// 同一产物有多张卡时选哪一张。玩家在预览里换线就是换一个选择器。
pub trait Chooser {
    /// `makers` 已按优先级和卡编号排好，返回被选中的卡编号。
    fn pick(&self, res: Res, makers: &[&Card]) -> Option<CardId>;
}

/// 默认：优先级最高、编号最小的那张。
pub struct FirstMaker;

impl Chooser for FirstMaker {
    fn pick(&self, _: Res, makers: &[&Card]) -> Option<CardId> {
        makers.first().map(|c| c.id)
    }
}

/// 玩家指定某些产物走某张卡，其余走默认。指定的卡不存在时退回默认。
#[derive(Default)]
pub struct Overrides(pub BTreeMap<Res, CardId>);

impl Chooser for Overrides {
    fn pick(&self, res: Res, makers: &[&Card]) -> Option<CardId> {
        self.0
            .get(&res)
            .filter(|id| makers.iter().any(|c| c.id == **id))
            .copied()
            .or_else(|| FirstMaker.pick(res, makers))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub card: CardId,
    pub batches: u64,
    /// 展开深度，原料一侧最深。
    pub depth: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// 从库存里拿的数量。
    pub used: BTreeMap<Res, u64>,
    pub steps: Vec<Step>,
    /// 缺口，原因可能是没有工艺卡或循环。
    pub missing: BTreeMap<Res, u64>,
    /// 发现的循环路径，如 锭 → 粉 → 锭。
    pub cycles: Vec<Vec<Key>>,
    /// 任务量：所有步骤输入的物品件数之和。
    pub volume: u64,
    /// 流体量：所有步骤流体输入的毫升之和。
    pub fluid_volume: u64,
}

impl Plan {
    /// 没有缺口也没有循环才能确认。
    pub fn confirmable(&self) -> bool {
        self.missing.is_empty() && self.cycles.is_empty()
    }
}

struct Walk<'a> {
    book: &'a CardBook,
    chooser: &'a dyn Chooser,
    ledger: BTreeMap<Res, u64>,
    plan: Plan,
}

impl Walk<'_> {
    fn need(&mut self, res: Res, qty: u64, path: &mut Vec<Res>, depth: u32) {
        let have = self.ledger.entry(res).or_insert(0);
        let take = (*have).min(qty);
        *have -= take;
        if take > 0 {
            *self.plan.used.entry(res).or_insert(0) += take;
        }
        let rest = qty - take;
        if rest == 0 {
            return;
        }
        if path.contains(&res) {
            let mut cycle: Vec<Key> = path
                .iter()
                .skip_while(|p| **p != res)
                .map(|p| p.1)
                .collect();
            cycle.push(res.1);
            self.plan.cycles.push(cycle);
            *self.plan.missing.entry(res).or_insert(0) += rest;
            return;
        }
        let makers = self.book.makers(res.0, res.1);
        let card = self
            .chooser
            .pick(res, &makers)
            .and_then(|id| self.book.get(id));
        let Some(card) = card else {
            *self.plan.missing.entry(res).or_insert(0) += rest;
            return;
        };
        let per = card.yield_of(res.0, res.1);
        let batches = rest.div_ceil(per);
        // 多出的产物（含副产物）完工后回到存储，本次计划里后面的分支可以接着用。
        for o in &card.outputs {
            let made = o.qty * batches - if (o.medium, o.key) == res { rest } else { 0 };
            if made > 0 {
                *self.ledger.entry((o.medium, o.key)).or_insert(0) += made;
            }
        }
        self.record(card, batches, depth);
        path.push(res);
        for i in &card.inputs {
            self.need((i.medium, i.key), i.qty * batches, path, depth + 1);
        }
        path.pop();
    }

    fn record(&mut self, card: &Card, batches: u64, depth: u32) {
        match self.plan.steps.iter_mut().find(|s| s.card == card.id) {
            Some(s) => {
                s.batches += batches;
                s.depth = s.depth.max(depth);
            }
            None => self.plan.steps.push(Step {
                card: card.id,
                batches,
                depth,
            }),
        }
        for i in &card.inputs {
            match i.medium {
                Medium::Item => self.plan.volume += i.qty * batches,
                Medium::Fluid => self.plan.fluid_volume += i.qty * batches,
            }
        }
    }
}

/// 展开需求。`stock` 是预览时的可用库存，函数内部用临时账本，不改动它。
pub fn expand(
    book: &CardBook,
    stock: &BTreeMap<Res, u64>,
    requests: &[Request],
    chooser: &dyn Chooser,
) -> Plan {
    let mut w = Walk {
        book,
        chooser,
        ledger: stock.clone(),
        plan: Plan::default(),
    };
    for r in requests {
        w.need((r.medium, r.key), r.qty, &mut Vec::new(), 0);
    }
    w.plan
}
