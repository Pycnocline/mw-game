//! 本机物理里的一辆：记得最近每一步在哪，服务端的结果到了就和当时比。
use crate::catalog::Catalog;
use crate::heading::Heading;
use crate::launch::grid_of;
use crate::slip::{length, short};
use mw_motion::Pose;
use mw_space_store::Space;
use mw_vehicle::{CraftId, Memory, World as Physics};
use std::collections::VecDeque;

/// 记多少步。
const KEEP: usize = 180;
/// 差得比这少就不管，免得停着的时候一直动：格、弧度、格每秒。
const CLOSE: [f64; 3] = [0.02, 0.004, 0.06];
/// 差得比这多，说明本机算的靠不住。
const FAR: [f64; 3] = [1.5, 0.3, 5.0];

/// 和服务端在同一步差多少。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Gap {
    /// 几乎一样。
    Close,
    /// 要改。
    Off,
    /// 差得很远。
    Far,
}

fn gap(truth: &Pose, mine: &Pose) -> Gap {
    let less = |a: [f64; 3], b: [f64; 3]| length(std::array::from_fn(|i| a[i] - b[i]));
    let turn = short(truth.turn.then_inner(mine.turn.inverse()));
    let angle = 2.0 * turn.0[3].clamp(-1.0, 1.0).acos();
    let speed = less(truth.velocity, mine.velocity).max(less(truth.spin, mine.spin));
    let off = [less(truth.at, mine.at), angle, speed];
    let beyond = |most: [f64; 3]| off.iter().zip(most).any(|(o, m)| *o > m);
    match (beyond(CLOSE), beyond(FAR)) {
        (_, true) => Gap::Far,
        (true, _) => Gap::Off,
        _ => Gap::Close,
    }
}

/// 走完一步时的样子。
struct Mark {
    step: u64,
    pose: Pose,
    memory: Memory,
}

pub(super) struct Ghost {
    pub id: CraftId,
    heading: Heading,
    /// 方块是第几次修订的。
    pub revision: u64,
    past: VecDeque<Mark>,
}

impl Ghost {
    pub fn build(
        physics: &mut Physics,
        catalog: &Catalog,
        space: &Space,
        (heading, revision): (Heading, u64),
        pose: &Pose,
    ) -> Option<Self> {
        let grid = grid_of(space, catalog, heading);
        Some(Self {
            id: physics.add(grid, &heading.to_grid(pose)).ok()?,
            heading,
            revision,
            past: VecDeque::new(),
        })
    }

    /// 方块变了：只改变了的格子。改完物理里没了或散了架就返回 `false`，要重建。
    pub fn refit(
        &mut self,
        physics: &mut Physics,
        catalog: &Catalog,
        space: &Space,
        revision: u64,
    ) -> bool {
        let new = grid_of(space, catalog, self.heading);
        let Some(old) = physics.grid(self.id) else {
            return false;
        };
        let mut changes: Vec<_> = new
            .iter()
            .filter(|(at, c)| old.get(*at) != Some(*c))
            .map(|(at, c)| (at, Some(*c)))
            .collect();
        let gone = old.iter().filter(|(at, _)| new.get(*at).is_none());
        changes.extend(gone.map(|(at, _)| (at, None)));
        self.revision = revision;
        changes.is_empty()
            || physics
                .edit_many(self.id, &changes)
                .is_ok_and(|events| events.is_empty())
    }

    pub fn pose(&self, physics: &Physics) -> Option<Pose> {
        Some(self.heading.to_space(&physics.pose(self.id)?))
    }

    /// 有多少格，越大重走一步越贵。
    pub fn cells(&self, physics: &Physics) -> u64 {
        physics.grid(self.id).map_or(0, |g| g.len() as u64)
    }

    /// 记下走完第 `step` 步时的样子。
    pub fn note(&mut self, physics: &Physics, step: u64) {
        let (Some(pose), Some(memory)) = (self.pose(physics), physics.memory(self.id)) else {
            return;
        };
        while self.past.back().is_some_and(|m| m.step >= step) {
            self.past.pop_back();
        }
        self.past.push_back(Mark { step, pose, memory });
        while self.past.len() > KEEP {
            self.past.pop_front();
        }
    }

    fn at(&self, step: u64) -> Option<&Mark> {
        let i = self.past.binary_search_by_key(&step, |m| m.step).ok()?;
        self.past.get(i)
    }

    /// 走完第 `step` 步时和服务端差多少；那一步没记着时没有。
    pub fn gap(&self, step: u64, truth: &Pose) -> Option<Gap> {
        Some(gap(truth, &self.at(step)?.pose))
    }

    /// 摆成走完第 `step` 步时服务端说的样子。服务端不说的（轮子转到哪、进了多少水）照自己当时记的。
    pub fn rewind(&mut self, physics: &mut Physics, step: u64, truth: &Pose) {
        let _ = physics.set_pose(self.id, &self.heading.to_grid(truth));
        if let Some(memory) = self.at(step).map(|m| &m.memory) {
            physics.recall(self.id, memory);
        }
        self.past.retain(|m| m.step < step);
        self.note(physics, step);
    }

    /// 画面用的：最近两步之间。
    pub fn between(&self, k: f64) -> Option<Pose> {
        let last = &self.past.back()?.pose;
        let before = self.past.iter().rev().nth(1).map_or(last, |m| &m.pose);
        Some(crate::fleet::between(before, last, k.clamp(0.0, 1.0)))
    }
}
