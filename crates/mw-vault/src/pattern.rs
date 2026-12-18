//! 从配方生成工艺卡草稿。草稿只是编写台里的预填内容，玩家确认并消耗一张空白卡才得到工艺卡。

use crate::card::{Amount, Card, CardId, CardKind, MachineId};
use crate::media::Medium;
use crate::Key;

/// 配方的一个输入槽，可接受多种资源。
#[derive(Clone, Debug)]
pub struct RecipeSlot {
    pub options: Vec<(Medium, Key)>,
    pub qty: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct RecipeOut {
    pub amount: Amount,
    /// 出现概率，百分比。
    pub chance: u8,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub kind: CardKind,
    pub inputs: Vec<RecipeSlot>,
    pub outputs: Vec<RecipeOut>,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotDraft {
    pub options: Vec<(Medium, Key)>,
    pub qty: u64,
    /// 多选时预填库存最多的一种，仍须玩家确认。
    pub suggested: (Medium, Key),
    pub chosen: Option<(Medium, Key)>,
}

impl SlotDraft {
    pub fn needs_choice(&self) -> bool {
        self.options.len() > 1 && self.chosen.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    /// 配方没有保证产出的主产物。
    NoPrimary,
    /// 玩家选了概率产物当主产物，应改用专门的筛选工艺。
    ProbabilisticPrimary,
    /// 某个替代原料槽还没选。
    UnchosenSlot(usize),
    /// 没有空白工艺卡。
    NoBlank,
    BadChoice,
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub kind: CardKind,
    pub slots: Vec<SlotDraft>,
    pub outputs: Vec<RecipeOut>,
    pub primary: usize,
    pub duration_ms: u64,
    /// 网络里能执行该配方的供料口所连机器。
    pub executors: Vec<MachineId>,
    pub executor: Option<MachineId>,
}

impl Draft {
    /// `stock` 给出网络里某资源的数量，用来预填默认的替代原料。
    pub fn from_recipe(
        r: &Recipe,
        stock: &dyn Fn(Medium, Key) -> u64,
        executors: Vec<MachineId>,
    ) -> Result<Self, DraftError> {
        let primary = r
            .outputs
            .iter()
            .position(|o| o.chance >= 100)
            .ok_or(DraftError::NoPrimary)?;
        let slots = r
            .inputs
            .iter()
            .map(|s| {
                let suggested = *s
                    .options
                    .iter()
                    .max_by_key(|&&(m, k)| (stock(m, k), std::cmp::Reverse(k)))
                    .expect("slot has options");
                let chosen = (s.options.len() == 1).then_some(suggested);
                SlotDraft {
                    options: s.options.clone(),
                    qty: s.qty,
                    suggested,
                    chosen,
                }
            })
            .collect();
        let executor = executors
            .first()
            .copied()
            .filter(|_| r.kind == CardKind::Process);
        Ok(Self {
            kind: r.kind,
            slots,
            outputs: r.outputs.clone(),
            primary,
            duration_ms: r.duration_ms,
            executors,
            executor,
        })
    }

    pub fn choose(&mut self, slot: usize, option: (Medium, Key)) -> Result<(), DraftError> {
        let s = self.slots.get_mut(slot).ok_or(DraftError::BadChoice)?;
        if !s.options.contains(&option) {
            return Err(DraftError::BadChoice);
        }
        s.chosen = Some(option);
        Ok(())
    }

    /// 换主产物。概率产物不能当主产物。
    pub fn set_primary(&mut self, index: usize) -> Result<(), DraftError> {
        match self.outputs.get(index) {
            None => Err(DraftError::BadChoice),
            Some(o) if o.chance < 100 => Err(DraftError::ProbabilisticPrimary),
            Some(_) => {
                self.primary = index;
                Ok(())
            }
        }
    }

    pub fn set_executor(&mut self, machine: MachineId) -> bool {
        let ok = self.executors.contains(&machine);
        if ok {
            self.executor = Some(machine);
        }
        ok
    }

    /// 写卡：每个多选槽都选定，并消耗一张空白卡。没有执行位置的加工卡仍可写出，
    /// 卡上标注为空，计划展开时不选用，接入机器后用 `CardBook::bind` 补上。
    pub fn confirm(&self, id: CardId, priority: i32, blanks: &mut u32) -> Result<Card, DraftError> {
        if let Some(i) = self.slots.iter().position(SlotDraft::needs_choice) {
            return Err(DraftError::UnchosenSlot(i));
        }
        if *blanks == 0 {
            return Err(DraftError::NoBlank);
        }
        *blanks -= 1;
        let inputs = self
            .slots
            .iter()
            .map(|s| {
                let (medium, key) = s.chosen.unwrap_or(s.suggested);
                Amount {
                    medium,
                    key,
                    qty: s.qty,
                }
            })
            .collect();
        let sure = |i: usize, o: &RecipeOut| o.chance >= 100 && i != self.primary;
        let mut outputs = vec![self.outputs[self.primary].amount];
        outputs.extend(
            self.outputs
                .iter()
                .enumerate()
                .filter(|&(i, o)| sure(i, o))
                .map(|(_, o)| o.amount),
        );
        let maybe = self
            .outputs
            .iter()
            .filter(|o| o.chance < 100)
            .map(|o| (o.amount, o.chance))
            .collect();
        let machine = if self.kind == CardKind::Process {
            self.executor
        } else {
            None
        };
        Ok(Card {
            id,
            kind: self.kind,
            priority,
            inputs,
            outputs,
            duration_ms: self.duration_ms,
            machine,
            maybe,
        })
    }
}
