//! 联机时机器在不在转：挑出该问服务端的主格，记下答来的状态。
//!
//! 只记当前维度的；换维度时随 [`super::RigStands`] 一起丢掉。

use crate::game::VoxelGame;
use mw_factory_host::Motion;
use mw_world::BlockPos;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 隔多久问一次。
const EVERY: Duration = Duration::from_millis(500);

/// 服务端答来的状态。
#[derive(Default)]
pub(super) struct Told {
    motions: HashMap<BlockPos, Motion>,
    asked: Option<Instant>,
    /// 一次问不完时，下次从第几台接着问。
    from: usize,
}

impl Told {
    pub fn motion(&self, pos: BlockPos) -> Motion {
        self.motions.get(&pos).copied().unwrap_or_default()
    }

    /// 从 `all` 里轮流取最多 `most` 台。
    fn turn(&mut self, all: &[BlockPos], most: usize) -> Vec<[i32; 3]> {
        if self.from >= all.len() {
            self.from = 0;
        }
        let count = most.min(all.len());
        let picked = all.iter().cycle().skip(self.from).take(count);
        let picked = picked.map(|p| [p.x, p.y, p.z]).collect();
        self.from += count;
        picked
    }
}

impl VoxelGame {
    /// 该问服务端的机器主格，最多 `most` 台，机器更多时轮流问；没到时间、单机或附近没有机器时为空。
    /// 排成的压板线只问主机架。
    pub fn motion_ask(&mut self, most: usize) -> Option<Vec<[i32; 3]>> {
        if self.dim.simulation.state().factory.is_some() || !self.remote_ready() {
            return None;
        }
        let rigs = &mut self.dim.rigs;
        if rigs.told.asked.is_some_and(|t| t.elapsed() < EVERY) {
            return None;
        }
        rigs.told.asked = Some(Instant::now());
        let lines = rigs.lines.as_ref();
        let on_line = |p: &BlockPos| lines.is_some_and(|l| l.press_of(*p).is_some());
        let mut all: Vec<BlockPos> = lines.into_iter().flat_map(|l| l.presses()).collect();
        let spots = rigs.chunks.values().flat_map(|c| c.keys());
        all.extend(spots.filter(|p| !on_line(p)));
        // 拆掉的不再记着。
        if rigs.told.motions.len() > 2 * all.len() + most {
            rigs.told.motions.clear();
        }
        (!all.is_empty()).then(|| rigs.told.turn(&all, most))
    }

    /// 收下服务端的回答。
    pub fn tell_motions(&mut self, told: &[([i32; 3], Motion)]) {
        let told = told
            .iter()
            .map(|(p, m)| (BlockPos::new(p[0], p[1], p[2]), *m));
        self.dim.rigs.told.motions.extend(told);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crowd_larger_than_one_question_takes_turns() {
        let all: Vec<BlockPos> = (0..5).map(|x| BlockPos::new(x, 0, 0)).collect();
        let mut told = Told::default();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..3 {
            let asked = told.turn(&all, 2);
            assert_eq!(asked.len(), 2);
            seen.extend(asked);
        }
        assert_eq!(seen.len(), 5);
        assert_eq!(told.turn(&all[..1], 9), [[0, 0, 0]]);
        assert!(told.turn(&[], 9).is_empty());
    }
}
