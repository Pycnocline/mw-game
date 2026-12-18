//! 供料口：每个口最多放 8 张加工卡，整批送料，机器的输入罐按固定规则分配。

use crate::card::{Amount, CardId};
use crate::media::Medium;
use crate::Key;

pub const MAX_CARDS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedMode {
    /// 上一批原料被机器完全吃进之前，不推下一批，也不推别的卡。
    Batch,
    /// 连续送料，界面提示混料风险。
    Continuous,
}

#[derive(Clone, Debug)]
pub struct FeedPort {
    pub cards: Vec<CardId>,
    pub mode: FeedMode,
}

impl Default for FeedPort {
    fn default() -> Self {
        Self {
            cards: Vec::new(),
            mode: FeedMode::Batch,
        }
    }
}

impl FeedPort {
    /// 放入一张卡。满 8 张或已放过返回 `false`。
    pub fn install(&mut self, card: CardId) -> bool {
        if self.cards.len() >= MAX_CARDS || self.cards.contains(&card) {
            return false;
        }
        self.cards.push(card);
        true
    }

    pub fn remove(&mut self, card: CardId) -> bool {
        let n = self.cards.len();
        self.cards.retain(|&c| c != card);
        self.cards.len() != n
    }

    /// 连续送料有混料风险，界面据此提示。
    pub fn mix_risk(&self) -> bool {
        self.mode == FeedMode::Continuous
    }
}

/// 机器输入罐的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tank {
    pub id: u32,
    pub capacity: u64,
    pub fluid: Option<Key>,
    pub amount: u64,
}

impl Tank {
    pub fn space(&self) -> u64 {
        self.capacity - self.amount
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushBlock {
    /// 目标储罐空间不足，缺多少毫升。
    TankSpace { short: u64 },
    /// 没有可用储罐。`blocker` 是占着罐的残液。
    NoTank {
        fluid: Key,
        blocker: Option<(u32, Key)>,
    },
}

/// 把一批流体输入分配给储罐：先找已装同种液体且空间足够的储罐，再找空储罐，按编号升序。
/// 任何一项放不下就整批不推，返回 (储罐, 液体, 毫升)。
pub fn assign_tanks(tanks: &[Tank], inputs: &[Amount]) -> Result<Vec<(u32, Key, u64)>, PushBlock> {
    let mut tanks: Vec<Tank> = tanks.to_vec();
    tanks.sort_by_key(|t| t.id);
    let mut plan = Vec::new();
    for a in inputs.iter().filter(|a| a.medium == Medium::Fluid) {
        let same = tanks
            .iter()
            .position(|t| t.fluid == Some(a.key) && t.space() >= a.qty);
        let empty = || {
            tanks
                .iter()
                .position(|t| t.fluid.is_none() && t.amount == 0 && t.space() >= a.qty)
        };
        let Some(i) = same.or_else(empty) else {
            let partial = tanks
                .iter()
                .filter(|t| t.fluid == Some(a.key))
                .map(|t| a.qty - t.space().min(a.qty))
                .min();
            if let Some(short) = partial {
                return Err(PushBlock::TankSpace { short });
            }
            let blocker = tanks
                .iter()
                .find(|t| t.fluid.is_some_and(|f| f != a.key) && t.amount > 0)
                .map(|t| (t.id, t.fluid.unwrap()));
            return Err(PushBlock::NoTank {
                fluid: a.key,
                blocker,
            });
        };
        tanks[i].fluid = Some(a.key);
        tanks[i].amount += a.qty;
        plan.push((tanks[i].id, a.key, a.qty));
    }
    Ok(plan)
}

/// 整批检查：一批里的物品和流体一起看，全部放得下才推送，否则一件不推。
/// `item_room` 给出机器对某物品还能收多少。
pub fn can_push(
    batch: &[Amount],
    tanks: &[Tank],
    item_room: &dyn Fn(Key) -> u64,
) -> Result<(), PushBlock> {
    assign_tanks(tanks, batch)?;
    for a in batch.iter().filter(|a| a.medium == Medium::Item) {
        let room = item_room(a.key);
        if room < a.qty {
            return Err(PushBlock::TankSpace {
                short: a.qty - room,
            });
        }
    }
    Ok(())
}
