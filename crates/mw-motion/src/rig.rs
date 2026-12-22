//! 一组互相挂接的空间。
use crate::quat::{add, scale, unit, Quat};
use crate::{Drive, Pose, Time};
use std::f64::consts::TAU;
use std::fmt;

/// 空间编号，只在所属的 [`Rig`] 里有效。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpaceId(u32);

impl SpaceId {
    /// 按加入次序排的序号，从零起。
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// 空间怎么动。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// 绕自己格子里的一根轴转，轴过空间原点，驱动按圈计。
    Spin([f64; 3]),
    /// 沿外层的一个方向平移，驱动按格计。
    Slide([f64; 3]),
}

/// 驱动为零时空间摆在外层的哪里、朝向如何。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// 原点位置。
    pub at: [f64; 3],
    /// 朝向。
    pub turn: Quat,
}

/// 加入空间失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RigError {
    /// 外层空间不存在。
    NoParent,
    /// 位置、朝向或轴不是有效的数。
    BadShape,
}

impl fmt::Display for RigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoParent => "要挂接的外层空间不存在",
            Self::BadShape => "空间的位置、朝向或轴无效",
        })
    }
}

impl std::error::Error for RigError {}

#[derive(Clone, Copy, Debug)]
struct Space {
    parent: Option<SpaceId>,
    seat: Seat,
    act: Act,
    drive: Drive,
}

impl Space {
    fn pose(&self, now: Time) -> Pose {
        let (place, rate) = self.drive.at(now);
        let Seat { at, turn } = self.seat;
        match self.act {
            Act::Spin(axis) => Pose {
                at,
                // 去掉整圈再乘，转了很多圈以后角度仍然精确。
                turn: turn.then_inner(Quat::about(axis, place.fract() * TAU)),
                velocity: [0.0; 3],
                spin: scale(turn.apply(axis), rate * TAU),
            },
            Act::Slide(way) => Pose {
                at: add(at, scale(way, place)),
                turn,
                velocity: scale(way, rate),
                spin: [0.0; 3],
            },
        }
    }
}

/// 一座巨构里所有会动的空间。外层必须先加入，所以挂接关系不会成环。
#[derive(Clone, Debug, Default)]
pub struct Rig {
    spaces: Vec<Space>,
}

impl Rig {
    /// 空的一组。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 加入一个空间，`parent` 为空时直接挂在世界上。轴和方向会自动归一。
    ///
    /// # Errors
    ///
    /// 外层不存在，或位置、朝向、轴无效时返回 [`RigError`]，不改变现有空间。
    pub fn add(
        &mut self,
        parent: Option<SpaceId>,
        seat: Seat,
        act: Act,
        drive: Drive,
    ) -> Result<SpaceId, RigError> {
        if parent.is_some_and(|p| p.index() >= self.spaces.len()) {
            return Err(RigError::NoParent);
        }
        let turn = seat.turn.normalized().ok_or(RigError::BadShape)?;
        if !seat.at.iter().all(|v| v.is_finite()) {
            return Err(RigError::BadShape);
        }
        let act = match act {
            Act::Spin(axis) => Act::Spin(unit(axis).ok_or(RigError::BadShape)?),
            Act::Slide(way) => Act::Slide(unit(way).ok_or(RigError::BadShape)?),
        };
        let id = SpaceId(u32::try_from(self.spaces.len()).map_err(|_| RigError::BadShape)?);
        let seat = Seat { turn, ..seat };
        self.spaces.push(Space {
            parent,
            seat,
            act,
            drive,
        });
        Ok(id)
    }

    /// 空间当前的驱动。
    #[must_use]
    pub fn drive(&self, id: SpaceId) -> Option<Drive> {
        self.spaces.get(id.index()).map(|s| s.drive)
    }

    /// 换上新的驱动，返回空间是否存在。
    pub fn set_drive(&mut self, id: SpaceId, drive: Drive) -> bool {
        let slot = self.spaces.get_mut(id.index());
        slot.map(|s| s.drive = drive).is_some()
    }

    /// 某一刻空间相对世界的姿态，外层的运动已经算进去。
    #[must_use]
    pub fn pose(&self, id: SpaceId, now: Time) -> Option<Pose> {
        let mut space = self.spaces.get(id.index())?;
        let mut pose = space.pose(now);
        while let Some(parent) = space.parent {
            space = self.spaces.get(parent.index())?;
            pose = space.pose(now).carry(&pose);
        }
        Some(pose)
    }
}
