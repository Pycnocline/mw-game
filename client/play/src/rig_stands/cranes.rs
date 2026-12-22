//! 大堆芯池沿上的换料桥：堆芯有燃料棒进出时走一趟又一趟，走完手上这趟才停。
//!
//! 一趟是造型的一整个循环，起止都停在燃料口上方。只用于画面，不进存档。

use super::spectacles::{stand, Placement};
use mw_scene::voxel::rig::crowd::Stand;
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 造型名，见 `tools/pack_rigs_refuel.py`。
pub(super) const RIG: &str = "refuel_bridge";
/// 造型占的格子相对朝北的控制器：格架顶上一格到池沿上三格。
const PLACE: Placement = Placement {
    low: [-9, -10, 0],
    high: [9, 3, 18],
    lit_from: [[0, 2, 9], [0, 5, 9]],
};
/// 一趟几秒，和造型的循环一样长。
const TRIP_S: f32 = 24.;

#[derive(Clone, Copy, Debug)]
struct Crane {
    turn: u8,
    busy: bool,
    /// 这一趟走了几秒，0 是停着。
    at_s: f32,
    light: [u8; 2],
}

/// 当前维度里看得到的换料桥。
#[derive(Default)]
pub(super) struct Cranes(BTreeMap<BlockPos, Crane>);

impl Cranes {
    /// 换上新读到的一批，走到一半的接着走。
    pub fn set(&mut self, seen: &[Spectacle], light: impl Fn(BlockPos, u8, &Placement) -> [u8; 2]) {
        let was = std::mem::take(&mut self.0);
        for s in seen {
            let SpectacleKind::RefuelBridge { turn } = s.kind else {
                continue;
            };
            let old = was.get(&s.at).filter(|c| c.turn == turn);
            let crane = Crane {
                turn,
                busy: s.permille > 0,
                at_s: old.map_or(0., |c| c.at_s),
                light: light(s.at, turn, &PLACE),
            };
            self.0.insert(s.at, crane);
        }
    }

    pub fn run(&mut self, dt: f32) {
        for c in self.0.values_mut() {
            if !c.busy && c.at_s == 0. {
                continue;
            }
            c.at_s += dt;
            if c.at_s >= TRIP_S {
                c.at_s = if c.busy { c.at_s % TRIP_S } else { 0. };
            }
        }
    }

    pub fn stands(&self, rig: u32) -> impl Iterator<Item = Stand> + '_ {
        let cranes = self.0.iter();
        cranes.map(move |(at, c)| stand(*at, c.turn, &PLACE, rig, c.at_s, c.light))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: BlockPos = BlockPos::new(10, 20, 30);

    fn seen(turn: u8, permille: u16) -> [Spectacle; 1] {
        [Spectacle {
            kind: SpectacleKind::RefuelBridge { turn },
            at: HOME,
            radius: 0,
            permille,
        }]
    }

    #[test]
    fn a_trip_once_begun_is_finished_and_then_it_parks() {
        let mut c = Cranes::default();
        let mut step = |permille, dt| {
            c.set(&seen(0, permille), |_, _, _| [0; 2]);
            c.run(dt);
            c.0[&HOME].at_s
        };
        assert_eq!(step(0, 9.), 0.);
        assert_eq!(step(1000, 5.), 5.);
        assert_eq!(step(0, 10.), 15.);
        assert_eq!(step(0, 10.), 0.);
        assert_eq!(step(0, 10.), 0.);
        // 还在换料就接着走下一趟。
        assert_eq!(step(1000, 20.), 20.);
        assert_eq!(step(1000, 5.), 1.);
    }

    #[test]
    fn it_sits_on_the_rim_whichever_way_the_core_faces() {
        // 朝北、东、南、西：池子依次在控制器的南、西、北、东边。
        let corners = [[1, 10, 30], [-8, 10, 21], [1, 10, 12], [10, 10, 21]];
        for (turn, corner) in (0u8..).zip(corners) {
            let mut c = Cranes::default();
            c.set(&seen(turn, 0), |_, _, _| [0; 2]);
            let stand = c.stands(7).next().unwrap();
            assert_eq!(stand.placed.at, corner.map(|v| v as f32), "朝向 {turn}");
        }
    }
}
