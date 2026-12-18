//! 工艺卡：装配卡由自动装配台直接执行，加工卡经供料口推给相邻机器。

use crate::media::Medium;
use crate::Key;

pub type CardId = u32;
/// 执行加工卡的机器（供料口所贴的那台）。
pub type MachineId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    /// 自动装配台执行，没有外部机器。
    Assembly,
    /// 放进供料口，由供料口把原料推给机器。
    Process,
}

/// 一种资源及数量。流体按毫升，物品按件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amount {
    pub medium: Medium,
    pub key: Key,
    pub qty: u64,
}

impl Amount {
    pub fn item(key: Key, qty: u64) -> Self {
        Self {
            medium: Medium::Item,
            key,
            qty,
        }
    }

    pub fn fluid(key: Key, ml: u64) -> Self {
        Self {
            medium: Medium::Fluid,
            key,
            qty: ml,
        }
    }
}

/// 一张工艺卡描述一整批：输入什么、产出什么、预计多久。
#[derive(Clone, Debug)]
pub struct Card {
    pub id: CardId,
    pub kind: CardKind,
    /// 同一产物有多张卡时，优先级高的先选，再按卡编号。
    pub priority: i32,
    pub inputs: Vec<Amount>,
    /// 第一项是主产物，其余是预计副产物。
    pub outputs: Vec<Amount>,
    pub duration_ms: u64,
    /// 加工卡的执行机器。装配卡为 `None`；加工卡为 `None` 表示“当前没有执行位置”。
    pub machine: Option<MachineId>,
    /// 有概率的副产物（百分比）。只作提示，不参与计划需求。
    pub maybe: Vec<(Amount, u8)>,
}

impl Card {
    pub fn primary(&self) -> Amount {
        self.outputs[0]
    }

    /// 能被计划选用：加工卡必须有执行位置。
    pub fn usable(&self) -> bool {
        self.kind == CardKind::Assembly || self.machine.is_some()
    }

    /// 本卡每批产出某资源的数量，主产物与副产物都算。
    pub fn yield_of(&self, medium: Medium, key: Key) -> u64 {
        self.outputs
            .iter()
            .filter(|o| o.medium == medium && o.key == key)
            .map(|o| o.qty)
            .sum()
    }
}

/// 全部已知工艺卡，按卡编号排列。
#[derive(Clone, Debug, Default)]
pub struct CardBook {
    cards: Vec<Card>,
}

impl CardBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// 编号重复时返回 `false`，原卡不动。
    pub fn add(&mut self, card: Card) -> bool {
        if self.get(card.id).is_some() || card.outputs.is_empty() {
            return false;
        }
        self.cards.push(card);
        self.cards.sort_by_key(|c| c.id);
        true
    }

    pub fn get(&self, id: CardId) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id)
    }

    /// 给没有执行位置的加工卡接上机器，之后的预览就能选用它。
    pub fn bind(&mut self, id: CardId, machine: MachineId) -> bool {
        match self.cards.iter_mut().find(|c| c.id == id) {
            Some(c) => {
                c.machine = Some(machine);
                true
            }
            None => false,
        }
    }

    /// 能做出某资源的卡，按优先级从高到低、再按卡编号。
    pub fn makers(&self, medium: Medium, key: Key) -> Vec<&Card> {
        let mut v: Vec<&Card> = self
            .cards
            .iter()
            .filter(|c| c.usable() && c.yield_of(medium, key) > 0)
            .collect();
        v.sort_by_key(|c| (std::cmp::Reverse(c.priority), c.id));
        v
    }
}
