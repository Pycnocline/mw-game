//! 星痕升级树（终局 02）：12 个节点、点数、前置，空闲时可免费重置。
//!
//! 点数、效果与前置是占位值（见 `docs/design/endgame/content.md` 提议 A），改表即可，
//! 逻辑不变。

use crate::star_core::Perks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    SmeltParallel,
    MeltParallel,
    PlasmaParallel,
    CycleCut1,
    CycleCut2,
    FuelSaving1,
    FuelSaving2,
    IgniteSaving,
    HeatRecycle,
    MarkBoost,
    HeatBoost,
    FinalLicense,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    Output,
    Saving,
    Core,
}

pub const ALL: [Node; 12] = [
    Node::SmeltParallel,
    Node::MeltParallel,
    Node::PlasmaParallel,
    Node::CycleCut1,
    Node::CycleCut2,
    Node::FuelSaving1,
    Node::FuelSaving2,
    Node::IgniteSaving,
    Node::HeatRecycle,
    Node::MarkBoost,
    Node::HeatBoost,
    Node::FinalLicense,
];

impl Node {
    pub fn cost(self) -> u64 {
        match self {
            Node::SmeltParallel | Node::MeltParallel | Node::CycleCut2 => 3,
            Node::FuelSaving2 | Node::HeatBoost => 3,
            Node::PlasmaParallel | Node::MarkBoost => 4,
            Node::CycleCut1 | Node::FuelSaving1 | Node::HeatRecycle => 2,
            Node::IgniteSaving => 1,
            Node::FinalLicense => 5,
        }
    }

    pub fn branch(self) -> Branch {
        match self {
            Node::SmeltParallel
            | Node::MeltParallel
            | Node::PlasmaParallel
            | Node::CycleCut1
            | Node::CycleCut2 => Branch::Output,
            Node::HeatBoost | Node::FinalLicense => Branch::Core,
            _ => Branch::Saving,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyError {
    Owned,
    /// 点数不够，缺几点。
    Points {
        missing: u64,
    },
    /// 前置节点没买。
    NeedNode(Node),
    NeedPlasmaBay,
    /// 本分支至少已分配的点数。
    NeedBranchPoints(u64),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    owned: Vec<Node>,
    /// 是否已建成等离子舱（由调用方告知）。
    pub plasma_built: bool,
}

impl Tree {
    pub fn owned(&self) -> &[Node] {
        &self.owned
    }

    pub fn has(&self, n: Node) -> bool {
        self.owned.contains(&n)
    }

    pub fn spent(&self) -> u64 {
        self.owned.iter().map(|n| n.cost()).sum()
    }

    fn branch_spent(&self, b: Branch) -> u64 {
        self.owned
            .iter()
            .filter(|n| n.branch() == b)
            .map(|n| n.cost())
            .sum()
    }

    /// 买节点。`earned` 是累计已得点数；可用点数为 `earned − 已花`。
    pub fn buy(&mut self, n: Node, earned: u64) -> Result<(), BuyError> {
        if self.has(n) {
            return Err(BuyError::Owned);
        }
        let free = earned.saturating_sub(self.spent());
        if free < n.cost() {
            return Err(BuyError::Points {
                missing: n.cost() - free,
            });
        }
        match n {
            Node::CycleCut2 if !self.has(Node::CycleCut1) => {
                return Err(BuyError::NeedNode(Node::CycleCut1))
            }
            Node::FuelSaving2 if !self.has(Node::FuelSaving1) => {
                return Err(BuyError::NeedNode(Node::FuelSaving1))
            }
            Node::PlasmaParallel if !self.plasma_built => return Err(BuyError::NeedPlasmaBay),
            Node::MarkBoost if self.branch_spent(Branch::Saving) < 3 => {
                return Err(BuyError::NeedBranchPoints(3))
            }
            Node::FinalLicense => {
                if !self.has(Node::HeatBoost) {
                    return Err(BuyError::NeedNode(Node::HeatBoost));
                }
                if !self.has(Node::PlasmaParallel) {
                    return Err(BuyError::NeedNode(Node::PlasmaParallel));
                }
            }
            _ => {}
        }
        self.owned.push(n);
        Ok(())
    }

    /// 空闲时免费重置全部节点；有舱在工作时拒绝。
    pub fn reset(&mut self, all_idle: bool) -> bool {
        if all_idle {
            self.owned.clear();
        }
        all_idle
    }

    /// 终局配方许可是否开放。
    pub fn final_license(&self) -> bool {
        self.has(Node::FinalLicense)
    }

    /// 折算成核心与舱使用的加成。
    pub fn perks(&self) -> Perks {
        let h = |n| self.has(n);
        Perks {
            smelt_parallel_k: h(Node::SmeltParallel),
            melt_parallel_k: h(Node::MeltParallel),
            plasma_parallel: h(Node::PlasmaParallel) as u32,
            cycle_cut_pct: 10 * h(Node::CycleCut1) as u32 + 10 * h(Node::CycleCut2) as u32,
            fuel_saving_pct: 5 * h(Node::FuelSaving1) as u32 + 5 * h(Node::FuelSaving2) as u32,
            ignite_discount: if h(Node::IgniteSaving) { 50 } else { 0 },
            heat_bonus: if h(Node::HeatBoost) { 500 } else { 0 },
            fast_marks: h(Node::MarkBoost),
        }
    }
}
