//! 整机汽轮机组里的叶轮：转速跟着机组的出力走，开机慢慢转起来，停机慢慢停下。
//!
//! 出力来自 [`mw_world::spectacle`]，单机读本机工厂，联机随区块下发。只用于画面和声音，不进存档。

use super::spectacles::{stand, Placement};
use mw_scene::voxel::rig::crowd::Stand;
use mw_world::body::turned;
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 造型名，见 `tools/pack_rigs_turbine.py`。
pub(super) const RIG: &str = "turbine_rotor";
/// 造型占的格子就是蓝图里的整台机组；光取自缸壁外两侧，正对观察窗。
const PLACE: Placement = Placement {
    low: [-4, -4, 0],
    high: [4, 4, 53],
    lit_from: [[-5, 0, 30], [5, 0, 30]],
};
/// 从停着到满转速、从满转速到停下各要几秒。
const RISE_S: f32 = 12.;
const COAST_S: f32 = 30.;
/// 动作时间转满这么久归零：造型一圈 1.6 秒，这里是整圈数。
const WRAP_S: f32 = 1_600.;

/// 一台机组的叶轮。
#[derive(Clone, Copy, Debug)]
struct Rotor {
    turn: u8,
    /// 该转多快和现在转多快，满转速是 1。
    goal: f32,
    speed: f32,
    /// 按满转速折算，一共转了几秒。
    phase: f32,
    light: [u8; 2],
}

/// 当前维度里看得到的叶轮。
#[derive(Default)]
pub(super) struct Rotors(BTreeMap<BlockPos, Rotor>);

impl Rotors {
    /// 换上新读到的一批。头一次见到的直接按该有的转速转：那是刚载入，不是刚开机。
    pub fn set(&mut self, seen: &[Spectacle], light: impl Fn(BlockPos, u8, &Placement) -> [u8; 2]) {
        let was = std::mem::take(&mut self.0);
        for s in seen {
            let SpectacleKind::Rotor { turn } = s.kind else {
                continue;
            };
            let goal = f32::from(s.permille) / 1000.;
            let old = was.get(&s.at).filter(|r| r.turn == turn);
            let (speed, phase) = old.map_or((goal, 0.), |r| (r.speed, r.phase));
            let light = light(s.at, turn, &PLACE);
            self.0.insert(
                s.at,
                Rotor {
                    turn,
                    goal,
                    speed,
                    phase,
                    light,
                },
            );
        }
    }

    /// 走 `dt` 秒。
    pub fn run(&mut self, dt: f32) {
        for r in self.0.values_mut() {
            let step = (r.goal - r.speed).clamp(-dt / COAST_S, dt / RISE_S);
            // 这一步里转速匀着变，取中间的。
            r.phase = (r.phase + (r.speed + step / 2.) * dt) % WRAP_S;
            r.speed += step;
        }
    }

    pub fn stands(&self, rig: u32) -> impl Iterator<Item = Stand> + '_ {
        let rows = self.0.iter();
        rows.map(move |(at, r)| stand(*at, r.turn, &PLACE, rig, r.phase, r.light))
    }

    /// `radius` 格内最近的一台在转的：机身轴线上离 `at` 最近的一点，和它的转速。
    pub fn near(&self, at: [f32; 3], radius: f32) -> Option<([f32; 3], f32)> {
        let from = glam::Vec3::from(at);
        let spinning = self.0.iter().filter(|(_, r)| r.speed > 0.);
        let spots = spinning.map(|(home, r)| {
            let start = glam::Vec3::new(home.x as f32, home.y as f32, home.z as f32) + 0.5;
            let [x, y, z] = turned([0, 0, 1], r.turn).map(|v| v as f32);
            let along = glam::Vec3::new(x, y, z);
            let t = (from - start).dot(along).clamp(0., PLACE.high[2] as f32);
            let spot = start + along * t;
            (spot.distance(from), spot, r.speed)
        });
        let (_, spot, speed) = spots
            .filter(|(d, ..)| *d < radius)
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((spot.into(), speed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: BlockPos = BlockPos::new(10, 20, 30);

    fn seen(turn: u8, permille: u16) -> [Spectacle; 1] {
        [Spectacle {
            kind: SpectacleKind::Rotor { turn },
            at: HOME,
            radius: 0,
            permille,
        }]
    }

    #[test]
    fn it_loads_at_speed_then_coasts_down_and_stops() {
        let mut r = Rotors::default();
        r.set(&seen(0, 500), |_, _, _| [0; 2]);
        r.run(2.);
        let now = r.0[&HOME];
        assert_eq!((now.speed, now.phase), (0.5, 1.));
        r.set(&seen(0, 0), |_, _, _| [0; 2]);
        // 从一半降到零要 15 秒，平均转速四分之一：再转 3.75 秒的份。
        r.run(15.);
        let now = r.0[&HOME];
        assert!(now.speed.abs() < 1e-6 && (now.phase - 4.75).abs() < 1e-4);
        assert_eq!(r.near([10., 20., 30.], 9.), None);
        r.run(42.);
        assert!((r.0[&HOME].phase - 4.75).abs() < 1e-4);
    }

    #[test]
    fn it_lies_in_the_casing_whichever_way_the_set_faces() {
        // 朝北、东、南、西：机身依次伸向南、西、北、东。
        let corners = [[6, 16, 30], [-43, 16, 26], [6, 16, -23], [10, 16, 26]];
        for (turn, corner) in (0u8..).zip(corners) {
            let mut r = Rotors::default();
            r.set(&seen(turn, 1000), |_, _, _| [0; 2]);
            let stand = r.stands(7).next().unwrap();
            assert_eq!(stand.placed.at, corner.map(|v| v as f32), "朝向 {turn}");
        }
    }

    #[test]
    fn it_is_heard_from_the_nearest_point_of_the_long_body() {
        let mut r = Rotors::default();
        r.set(&seen(0, 1000), |_, _, _| [0; 2]);
        let beside = [14.5, 20.5, 60.5];
        assert_eq!(r.near(beside, 9.), Some(([10.5, 20.5, 60.5], 1.)));
        assert_eq!(r.near(beside, 3.), None);
    }
}
