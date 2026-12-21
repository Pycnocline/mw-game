//! 给依赖分支保留启动原料。每项按整组批次计数，不按物品数量展开。
//! 先满足展开时先完成的子树，避免抢走可逆工艺唯一的启动原料。

use super::Res;
use crate::card::{Card, CardId};
use crate::codec::{In, Names, Out};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Default, Debug)]
pub(crate) struct Claims {
    waiting: BTreeMap<Res, VecDeque<(CardId, u64)>>,
    assigned: BTreeMap<(CardId, Res), u64>,
}

impl Claims {
    pub fn reserve(&mut self, card: &Card, batches: u64) {
        for input in &card.inputs {
            // 展开已检查过每个乘积以及同介质输入总量。
            let n = input.qty * batches;
            let queue = self.waiting.entry((input.medium, input.key)).or_default();
            if let Some((_, total)) = queue.back_mut().filter(|(id, _)| *id == card.id) {
                *total += n;
            } else {
                queue.push_back((card.id, n));
            }
        }
    }

    /// 仅分配使用权，实物仍只记在任务暂存里。
    pub fn assign(&mut self, res: Res, mut n: u64) {
        let Some(queue) = self.waiting.get_mut(&res) else {
            return;
        };
        while n > 0 {
            let Some((id, remaining)) = queue.front_mut() else {
                break;
            };
            let assigned = n.min(*remaining);
            *self.assigned.entry((*id, res)).or_default() += assigned;
            n -= assigned;
            *remaining -= assigned;
            if *remaining == 0 {
                queue.pop_front();
            }
        }
    }

    pub fn consume(&mut self, card: &Card) -> bool {
        let key = |a: &crate::card::Amount| (card.id, (a.medium, a.key));
        if card
            .inputs
            .iter()
            .any(|a| self.assigned.get(&key(a)).copied().unwrap_or(0) < a.qty)
        {
            return false;
        }
        for a in &card.inputs {
            *self.assigned.get_mut(&key(a)).unwrap() -= a.qty;
        }
        true
    }
}

impl Claims {
    pub(crate) fn save(&self, o: &mut Out, names: &dyn Names) -> Result<(), String> {
        o.len(self.waiting.len());
        for (&(m, k), queue) in &self.waiting {
            o.res(m, k, names)?;
            o.len(queue.len());
            for &(card, n) in queue {
                o.u32(card);
                o.u64(n);
            }
        }
        o.len(self.assigned.len());
        for (&(card, (m, k)), &n) in &self.assigned {
            o.u32(card);
            o.res(m, k, names)?;
            o.u64(n);
        }
        Ok(())
    }

    pub(crate) fn load(i: &mut In, names: &dyn Names) -> Result<Self, String> {
        let mut out = Self::default();
        for _ in 0..i.len()? {
            let res = i.res(names)?;
            let mut queue = VecDeque::new();
            for _ in 0..i.len()? {
                queue.push_back((i.u32()?, i.u64()?));
            }
            out.waiting.insert(res, queue);
        }
        for _ in 0..i.len()? {
            let card = i.u32()?;
            let res = i.res(names)?;
            out.assigned.insert((card, res), i.u64()?);
        }
        Ok(out)
    }
}
