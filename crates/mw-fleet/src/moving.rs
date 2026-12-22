//! 载具上会转的部件此刻的姿态，画面用。
use crate::fleet::{Berth, Fleet, State};
use crate::ground::pos;
use mw_motion::{Pose, Quat};
use mw_space_store::SpaceKey;
use mw_vehicle::{Part, DIRS};
use mw_world::BlockPos;

/// 哪种会转的部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    /// 车轮，绕部件的 x 轴滚。
    Wheel,
    /// 推进桨，绕部件的 z 轴转。
    Propeller,
    /// 升力桨，绕部件的 y 轴转。
    Rotor,
}

/// 一个会转的部件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    /// 是什么。
    pub gear: Gear,
    /// 在空间哪一格。
    pub cell: BlockPos,
    /// 部件的姿态，原点在部件正中，-z 朝车头，还没算自转。坐标是空间的。
    pub pose: Pose,
    /// 自转了多少，弧度，前进时为正。桨由宿主按 [`Moving::power`] 累加。
    pub roll: f32,
    /// 桨出力的程度，-1 到 1。车轮恒为 0。
    pub power: f32,
}

impl Fleet {
    /// 车轮多大，格。
    #[must_use]
    pub fn wheel_radius(&self) -> f32 {
        self.physics.tune.wheel_radius
    }

    /// 一辆载具上全部会转的部件。冻结时车轮停在垂下来的位置。
    #[must_use]
    pub fn moving(&self, key: SpaceKey) -> Vec<Moving> {
        match self.berths.get(&key) {
            Some(b) => match b.state {
                State::Live(id) => self.spin(b, id),
                State::Frozen(..) => Vec::new(),
            },
            None => Vec::new(),
        }
    }

    fn spin(&self, b: &Berth, id: mw_vehicle::CraftId) -> Vec<Moving> {
        let place = |cell: [i32; 3], droop: f64, steer: f64| {
            let mid = cell.map(|v| f64::from(v) + 0.5);
            let grid = Pose {
                at: [mid[0], mid[1] - droop, mid[2]],
                turn: Quat::about([0.0, 1.0, 0.0], -steer),
                ..Pose::REST
            };
            b.heading.opposite_rest().carry(&grid)
        };
        let wheels = self.physics.wheels(id).iter().map(|w| Moving {
            gear: Gear::Wheel,
            cell: pos(b.heading.back(w.cell)),
            pose: place(w.cell, f64::from(w.droop), f64::from(w.steer)),
            roll: w.roll,
            power: 0.0,
        });
        let controls = self.physics.memory(id).unwrap_or_default().controls;
        let grid = self.physics.grid(id).into_iter().flat_map(|g| g.iter());
        let blades = grid.filter_map(|(cell, c)| {
            let Part::Propeller(way) = c.part else {
                return None;
            };
            let up = DIRS[usize::from(way)][1] != 0;
            let (gear, power) = if up {
                (
                    Gear::Rotor,
                    if controls.manned {
                        0.6 + 0.4 * controls.lift
                    } else {
                        0.0
                    },
                )
            } else {
                (Gear::Propeller, controls.throttle)
            };
            Some(Moving {
                gear,
                cell: pos(b.heading.back(cell)),
                pose: place(cell, 0.0, 0.0),
                roll: 0.0,
                power,
            })
        });
        wheels.chain(blades).collect()
    }
}
