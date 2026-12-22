//! 工厂控制器的运行部分：按游戏时间执行 [`mw_program::Program`]，在起了名字的方块间搬运。
//!
//! 本包不认识方块和物品表：宿主按坐标给出容器的 [`ItemStore`]，按规则给出物品集合。
//! 一件物品任何时刻只在一处：来源、目标，或控制器的暂存（目标和来源都收不下时）。
//! 执行只取决于推进的游戏毫秒数，分几步推进结果相同。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod exec;
mod save;

use mw_filter::Rule;
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_program::{Error, Program, Stmt};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 一个容器的共享句柄。
pub type Store = Shared<dyn ItemStore>;

/// 每个控制器最多连的方块数。
pub const MAX_LABELLED: usize = 128;
/// 一条搬运语句一次最多处理的物品种数。
pub const MOVE_KINDS: usize = 32;

/// 一台控制器。
pub struct Controller {
    program: Program,
    /// 规则文本到放行集合，装程序时由宿主算好。
    sets: BTreeMap<String, BTreeSet<u32>>,
    labels: BTreeMap<BlockPos, String>,
    /// 累计游戏毫秒。
    clock: u64,
    /// 各触发器下次执行的时刻。
    due: Vec<u64>,
    held: Vec<Stack>,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            program: Program {
                triggers: Vec::new(),
            },
            sets: BTreeMap::new(),
            labels: BTreeMap::new(),
            clock: 0,
            due: Vec::new(),
            held: Vec::new(),
        }
    }
}

fn rules<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a Rule>) {
    for stmt in stmts {
        match stmt {
            Stmt::Move(m) => out.extend(m.filter.as_ref()),
            Stmt::If(i) => {
                out.push(&i.filter);
                rules(&i.then, out);
                rules(&i.other, out);
            }
        }
    }
}

impl Controller {
    /// 当前程序。
    pub fn program(&self) -> &Program {
        &self.program
    }

    /// 装上一份程序；`select` 把每条规则判定成物品编号。超限时保留原程序。
    pub fn set_program(
        &mut self,
        program: Program,
        mut select: impl FnMut(&Rule) -> Vec<u32>,
    ) -> Result<(), Error> {
        mw_program::validate(&program)?;
        let mut all = Vec::new();
        for t in &program.triggers {
            rules(&t.body, &mut all);
        }
        self.sets = all
            .into_iter()
            .map(|r| (r.encode(), select(r).into_iter().collect()))
            .collect();
        self.due = program
            .triggers
            .iter()
            .map(|t| self.clock + u64::from(t.every) * 1000)
            .collect();
        self.program = program;
        Ok(())
    }

    /// 给一个方块起名或改名；`None` 去掉。超过 [`MAX_LABELLED`] 时返回 `false`。
    pub fn set_label(&mut self, pos: BlockPos, label: Option<String>) -> bool {
        match label {
            Some(label) => {
                if self.labels.len() >= MAX_LABELLED && !self.labels.contains_key(&pos) {
                    return false;
                }
                self.labels.insert(pos, label);
            }
            None => {
                self.labels.remove(&pos);
            }
        }
        true
    }

    /// 起了名字的方块，按坐标排序。
    pub fn labels(&self) -> impl Iterator<Item = (BlockPos, &str)> {
        self.labels.iter().map(|(&p, l)| (p, l.as_str()))
    }

    /// 暂存的物品。控制器被拆时宿主要把它们掉出来。
    pub fn held(&self) -> &[Stack] {
        &self.held
    }

    /// 推进 `ms` 游戏毫秒，执行到点的触发器，按时刻先后、同刻按书写顺序。
    ///
    /// `budget` 是本刻可用的容器操作数，多台控制器共用；用完后到点的触发器顺延。
    pub fn advance(
        &mut self,
        ms: u32,
        resolve: &mut dyn FnMut(BlockPos) -> Option<Store>,
        budget: &mut u32,
    ) {
        self.clock += u64::from(ms);
        while *budget > 0 {
            let next = self.due.iter().enumerate().min_by_key(|(i, &at)| (at, *i));
            let Some((index, &at)) = next else { return };
            if at > self.clock {
                return;
            }
            self.due[index] = at + u64::from(self.program.triggers[index].every) * 1000;
            exec::run(self, index, resolve, budget);
        }
    }
}
