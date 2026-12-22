//! 载具上会转的部件此刻的姿态，画面用。
use crate::fleet::{Berth, Fleet, State};
use crate::ground::pos;
use crate::mirror::Spin;
use mw_motion::{Pose, Quat};
use mw_space_store::SpaceKey;
use mw_vehicle::{Cell3, Controls, Part, DIRS};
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

    /// 一辆载具上全部会转的部件。冻结时没有。
    #[must_use]
    pub fn moving(&self, key: SpaceKey) -> Vec<Moving> {
        match self.berths.get(&key) {
            Some(b) => match &b.state {
                State::Live(id) => self.spin(b, *id),
                State::Mirrored(_, spin) => self.mirrored(b, spin),
                State::Frozen(..) => Vec::new(),
            },
            None => Vec::new(),
        }
    }

    fn spin(&self, b: &Berth, id: mw_vehicle::CraftId) -> Vec<Moving> {
        let wheels = self.physics.wheels(id).iter();
        let wheels = wheels.map(|w| wheel(b, w.cell, (w.droop, w.steer), w.roll));
        let controls = self.physics.memory(id).unwrap_or_default().controls;
        let grid = self.physics.grid(id).into_iter().flat_map(|g| g.iter());
        let blades = grid.filter_map(|(cell, c)| blade(b, cell, c.part, &controls));
        wheels.chain(blades).collect()
    }

    fn mirrored(&self, b: &Berth, spin: &Spin) -> Vec<Moving> {
        // 服务端不发悬挂压了多少，按停着时压下四成画。
        let droop = self.physics.tune.travel * 0.6;
        // 与物理同一条规矩：中间以前的轮子转向。
        let wheels = || spin.parts.iter().filter(|(_, p)| *p == Part::Wheel);
        let count = wheels().count().max(1) as f32;
        let middle = wheels().map(|(c, _)| c[2] as f32).sum::<f32>() / count;
        let each = spin.parts.iter().filter_map(|(cell, part)| match part {
            Part::Wheel => {
                let steers = middle - cell[2] as f32 > 0.4;
                let steer = if steers { spin.steer } else { 0.0 };
                Some(wheel(b, *cell, (droop, steer), spin.roll))
            }
            _ => blade(b, *cell, *part, &spin.controls),
        });
        each.collect()
    }
}

/// 物理格子里的一格换成空间里的部件姿态。
fn place(b: &Berth, cell: Cell3, droop: f32, steer: f32) -> Pose {
    let mid = cell.map(|v| f64::from(v) + 0.5);
    let grid = Pose {
        at: [mid[0], mid[1] - f64::from(droop), mid[2]],
        turn: Quat::about([0.0, 1.0, 0.0], -f64::from(steer)),
        ..Pose::REST
    };
    b.heading.opposite_rest().carry(&grid)
}

fn wheel(b: &Berth, cell: Cell3, (droop, steer): (f32, f32), roll: f32) -> Moving {
    Moving {
        gear: Gear::Wheel,
        cell: pos(b.heading.back(cell)),
        pose: place(b, cell, droop, steer),
        roll,
        power: 0.0,
    }
}

fn blade(b: &Berth, cell: Cell3, part: Part, controls: &Controls) -> Option<Moving> {
    let Part::Propeller(way) = part else {
        return None;
    };
    let up = DIRS[usize::from(way)][1] != 0;
    let (gear, power) = match (up, controls.manned) {
        (true, true) => (Gear::Rotor, 0.6 + 0.4 * controls.lift),
        (true, false) => (Gear::Rotor, 0.0),
        (false, _) => (Gear::Propeller, controls.throttle),
    };
    Some(Moving {
        gear,
        cell: pos(b.heading.back(cell)),
        pose: place(b, cell, 0.0, 0.0),
        roll: 0.0,
        power,
    })
}
