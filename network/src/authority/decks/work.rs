//! 设备搬动和用电改动的一条记录，和方块变化写进同一条日志。
use mw_factory_host::{Current, Haul};
use mw_save::{Reader, Writer};
use mw_world::BlockPos;

/// 对停放内容的一次改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) enum Work {
    Haul(Haul),
    /// 方块没了，内容倒出来。
    Discard(BlockPos),
    /// 充电口对上或分开、电动机要多少电。
    Current(Current),
}

impl Work {
    pub(super) fn write(&self, w: &mut Writer) {
        match self {
            Self::Haul(h) => {
                w.u8(h.turn % 4).pos(h.from).pos(h.to);
            }
            Self::Discard(at) => {
                w.u8(4).pos(*at);
            }
            Self::Current(Current::Meet(a, b)) => {
                w.u8(5).pos(*a).pos(*b);
            }
            Self::Current(Current::Part(at)) => {
                w.u8(6).pos(*at);
            }
            Self::Current(Current::Motor(at, need)) => {
                w.u8(7).pos(*at).u64(*need);
            }
        }
    }

    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match r.u8()? {
            turn @ 0..4 => Self::Haul(Haul {
                from: r.pos()?,
                to: r.pos()?,
                turn,
            }),
            4 => Self::Discard(r.pos()?),
            5 => Self::Current(Current::Meet(r.pos()?, r.pos()?)),
            6 => Self::Current(Current::Part(r.pos()?)),
            7 => Self::Current(Current::Motor(r.pos()?, r.u64()?)),
            _ => return Err("设备搬动的种类不认识".into()),
        })
    }
}
