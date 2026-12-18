//! 给依赖分支保留启动原料。每项按整组批次计数，不按物品数量展开。
//! 先满足展开时先完成的子树，避免抢走可逆工艺唯一的启动原料。

use super::Res;
use crate::card::{Card, CardId};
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
