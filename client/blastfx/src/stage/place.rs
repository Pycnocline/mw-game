//! 场摆在哪、格子多粗。新的爆炸落在外面时换粗一倍的格子把两边都装下，装不下才另起一片。
use super::Pile;
use crate::feel::{cell_for, reach, FINEST, WIDEST};
use crate::show::{Source, SAME};
use glam::{IVec3, Vec3};

/// 爆炸离场的边至少留这么多格，烟火才有地方散开。
const ROOM: f32 = 14.;
/// 场底比爆炸低这么多格，坑里也有烟。
const BELOW: f32 = 18.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// 最小角，从参照点量起，落在整格方块上。
    pub corner: IVec3,
    pub cell: f32,
    /// 旧场搬过来时的平移和倍数，还没搬完才不是原样。
    pub remap: [f32; 4],
}

/// 摆好之后的结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub place: Place,
    /// 旧的不要了，从零开始。
    pub fresh: bool,
    /// 换了格子大小时，旧场怎么搬。
    pub remap: Option<[f32; 4]>,
}

impl Place {
    fn new(middle: Vec3, below: f32, cell: f32) -> Self {
        let r = reach(cell);
        let corner = middle - Vec3::new(r.x * 0.5, below, r.z * 0.5);
        Self {
            corner: corner.floor().as_ivec3(),
            cell,
            remap: SAME,
        }
    }

    /// 装得下 `at` 这处爆炸的场。新摆的以整堆炸药为中心，连锁从角上烧过来也不会顶到边。
    pub fn fit(now: Option<Self>, at: Vec3, pile: Pile) -> Moved {
        let want = cell_for(pile.charges);
        let fresh = |cell: f32| {
            let whole = Self::new(pile.middle.with_y(at.y), BELOW * cell, cell);
            let place = if whole.holds(at) {
                whole
            } else {
                Self::new(at, BELOW * cell, cell)
            };
            Moved {
                place,
                fresh: true,
                remap: None,
            }
        };
        let Some(old) = now else { return fresh(want) };
        if old.holds(at) && want < old.cell * 2. {
            return Moved {
                place: old,
                fresh: false,
                remap: None,
            };
        }
        let mut cell = old.cell.max(want).max(FINEST);
        let was = old.corner.as_vec3() + reach(old.cell) * Vec3::new(0.5, BELOW / 80., 0.5);
        while cell < WIDEST {
            cell = (cell * 2.).min(WIDEST);
            let middle = (was + at) * 0.5;
            let low = was.y.min(at.y);
            let place = Self::new(middle.with_y(low), BELOW * cell, cell);
            if place.holds(at) && place.holds(was) {
                let k = cell / old.cell;
                let shift = (place.corner - old.corner).as_vec3() / old.cell;
                return Moved {
                    place,
                    fresh: false,
                    remap: Some(shift.extend(k).to_array()),
                };
            }
        }
        fresh(want)
    }

    fn holds(&self, at: Vec3) -> bool {
        let q = (at - self.corner.as_vec3()) / self.cell;
        let far = reach(1.) - ROOM;
        q.cmpgt(Vec3::splat(ROOM).with_y(4.)).all() && q.cmplt(far).all()
    }

    /// 记下还要做的搬动；上一次还没做的合在一起。
    pub fn after(mut self, remap: Option<[f32; 4]>) -> Self {
        if let Some(r) = remap {
            let was = self.remap;
            self.remap = std::array::from_fn(|i| {
                if i == 3 {
                    r[3] * was[3]
                } else {
                    r[i] * was[3] + was[i]
                }
            });
        }
        self
    }

    /// 搬动已经交给显卡。
    pub fn settled(self) -> Self {
        Self {
            remap: SAME,
            ..self
        }
    }

    /// 参照点坐标里的一处换成场里的格子。
    pub fn source(&self, at: Vec3, radius: f32, how: [f32; 4]) -> Source {
        let q = (at - self.corner.as_vec3()) / self.cell;
        Source {
            at: q.extend(radius / self.cell).to_array(),
            how,
        }
    }
}
