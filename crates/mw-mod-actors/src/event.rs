//! 生命周期事件：提交时入队，下一刻由系统发出。

use mw_runtime::{ActorDelta, Reader, Writer};

/// 生物生命周期事件。位置单位为毫米，朝向为毫度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorEvent {
    /// 进入活跃集（生成或区块唤醒）。
    Spawned {
        /// 实体编号。
        id: u64,
        /// 种类在本域名称表中的槽位。
        kind: u32,
        /// 位置。
        pos_mm: [i32; 3],
    },
    /// 位姿变化。
    Moved {
        /// 实体编号。
        id: u64,
        /// 位置。
        pos_mm: [i32; 3],
        /// 朝向。
        yaw_mdeg: i32,
    },
    /// 离开活跃集（销毁或停放）。
    Removed {
        /// 实体编号。
        id: u64,
    },
}

impl ActorEvent {
    /// 事件涉及的实体编号。
    pub fn id(&self) -> u64 {
        match *self {
            Self::Spawned { id, .. } | Self::Moved { id, .. } | Self::Removed { id } => id,
        }
    }

    pub(crate) fn from_delta(d: ActorDelta) -> Self {
        match d {
            ActorDelta::Spawned(r) => Self::Spawned {
                id: r.id,
                kind: r.kind.0,
                pos_mm: r.pose.pos_mm,
            },
            ActorDelta::Moved { id, pose } => Self::Moved {
                id,
                pos_mm: pose.pos_mm,
                yaw_mdeg: pose.yaw_mdeg,
            },
            ActorDelta::Removed { id } => Self::Removed { id },
        }
    }

    pub(crate) fn encode(&self, w: &mut Writer) {
        match *self {
            Self::Spawned { id, kind, pos_mm } => {
                w.u8(0).u64(id).u32(kind);
                pos_mm.iter().for_each(|&v| {
                    w.i32(v);
                });
            }
            Self::Moved {
                id,
                pos_mm,
                yaw_mdeg,
            } => {
                w.u8(1).u64(id);
                pos_mm.iter().for_each(|&v| {
                    w.i32(v);
                });
                w.i32(yaw_mdeg);
            }
            Self::Removed { id } => {
                w.u8(2).u64(id);
            }
        }
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let tag = r.u8()?;
        let id = r.u64()?;
        Ok(match tag {
            0 => Self::Spawned {
                id,
                kind: r.u32()?,
                pos_mm: [r.i32()?, r.i32()?, r.i32()?],
            },
            1 => Self::Moved {
                id,
                pos_mm: [r.i32()?, r.i32()?, r.i32()?],
                yaw_mdeg: r.i32()?,
            },
            2 => Self::Removed { id },
            t => return Err(format!("非法生物事件标记 {t}")),
        })
    }
}
