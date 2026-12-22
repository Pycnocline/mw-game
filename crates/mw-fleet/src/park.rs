//! 停车：摆正、对齐格子，放回世界。
use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, Lost, State};
use crate::ground::{cell, pos};
use crate::heading::Heading;
use mw_motion::Pose;
use mw_space_store::{CarryError, Moved, Place, SpaceKey, Spaces};
use mw_vehicle::Cell3;
use mw_world::{BlockId, BlockPos, World};
use std::collections::BTreeMap;
use std::fmt;

/// 停稳的标准：每秒移动不到这么多格，转动不到这么多弧度。
const STILL: f64 = 0.5;

/// 为什么停不下来。这时载具和世界都没有改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuck {
    /// 没有这辆载具。
    Missing,
    /// 还在动。
    Moving,
    /// 周围没有足够的空位。
    NoRoom,
    /// 周围还没加载。
    Unloaded,
}

impl fmt::Display for Stuck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "没有这辆载具",
            Self::Moving => "停稳了才能放下",
            Self::NoRoom => "周围空位不够，挪开一点再放",
            Self::Unloaded => "周围还没加载",
        })
    }
}

impl std::error::Error for Stuck {}

/// 放回世界的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parked {
    /// 核心落在世界的哪一格。
    pub core: BlockPos,
    /// 每一格从空间的哪里搬到世界的哪里。有内容的方块照此改位置。
    pub moved: Vec<Moved>,
    /// 摆正时转过几个直角，按面做的设置要跟着转。每个直角把 +x 转到 -z。
    pub turn: u8,
}

/// 清理残骸的结果。
#[derive(Clone, Debug, Default)]
pub struct Cleared {
    /// 放不下、拆成掉落物的方块。
    pub lost: Vec<Lost>,
    /// 放回世界的残骸。没有核心的，`core` 是范围正中那一格。
    pub parked: Vec<Parked>,
}

impl Fleet {
    /// 把停稳的载具摆正，放回世界。歪着的扶平，朝向取最近的直角。
    ///
    /// `free` 说明世界里哪些方块可以被盖掉。成功时返回核心的位置和搬运清单。
    ///
    /// # Errors
    ///
    /// 原因见 [`Stuck`]，此时什么都没改。
    pub fn park(
        &mut self,
        world: &mut World,
        spaces: &mut Spaces,
        catalog: &Catalog,
        key: SpaceKey,
        free: &dyn Fn(BlockId) -> bool,
    ) -> Result<Parked, Stuck> {
        let berth = self.berths.get(&key).ok_or(Stuck::Missing)?;
        let pose = self.pose_of(berth);
        let fast = |v: [f64; 3]| v.iter().map(|v| v * v).sum::<f64>().sqrt() > STILL;
        if fast(pose.velocity) || fast(pose.spin) {
            return Err(Stuck::Moving);
        }
        let turn = nearest(&pose);
        // 绕核心转正，核心尽量留在原来那一格。
        let pivot = pivot(berth);
        let mid = pose.point_out(pivot.map(|v| f64::from(v) + 0.5));
        let moved = turn.turn(pivot);
        let base: Cell3 = std::array::from_fn(|i| mid[i].floor() as i32 - moved[i]);

        let source = spaces.get(key).ok_or(Stuck::Missing)?.cells();
        let upright = spaces.create(None);
        if let Some(s) = spaces.get_mut(upright) {
            for (p, block) in &source {
                s.set(pos(turn.turn(cell(*p))), catalog.turned(*block, turn));
            }
        }
        let mut why = Stuck::NoRoom;
        for d in tries() {
            let origin = pos(std::array::from_fn(|i| base[i] + d[i]));
            match spaces.land(world, upright, origin, free) {
                Ok((_, list)) => {
                    spaces.remove(key);
                    if let Some(State::Live(id)) = self.berths.remove(&key).map(|b| b.state) {
                        self.physics.remove(id);
                    }
                    // 清单按扶正后的格子记，换回原来空间里的格子。
                    let was: BTreeMap<BlockPos, BlockPos> = source
                        .iter()
                        .map(|(p, _)| (pos(turn.turn(cell(*p))), *p))
                        .collect();
                    let home = |m: Moved| {
                        let Place::Space(_, p) = m.from else {
                            return m;
                        };
                        let from = Place::Space(key, was.get(&p).copied().unwrap_or(p));
                        Moved { from, ..m }
                    };
                    let list: Vec<Moved> = list.into_iter().map(home).collect();
                    for m in &list {
                        if let Place::World(p) = m.to {
                            self.ground_changed(p);
                        }
                    }
                    return Ok(Parked {
                        core: origin.offset(moved),
                        moved: list,
                        turn: turn.code(),
                    });
                }
                Err(CarryError::Unloaded(_)) => why = Stuck::Unloaded,
                Err(_) => {}
            }
        }
        spaces.remove(upright);
        Err(why)
    }

    /// 停稳了、等着清理的残骸。
    #[must_use]
    pub fn wrecks(&self) -> Vec<SpaceKey> {
        let still = |b: &Berth| match b.state {
            State::Live(id) => self.physics.status(id).is_some_and(|s| s.asleep),
            State::Frozen(..) | State::Mirrored(..) => false,
        };
        self.berths
            .iter()
            .filter(|(_, b)| b.core.is_none() && still(b))
            .map(|(k, _)| *k)
            .collect()
    }

    /// 撞断下来、没有核心的部分停稳后放回世界；放不下的拆成掉落物。
    pub fn clear_wrecks(
        &mut self,
        world: &mut World,
        spaces: &mut Spaces,
        catalog: &Catalog,
        free: &dyn Fn(BlockId) -> bool,
    ) -> Cleared {
        let mut out = Cleared::default();
        for key in self.wrecks() {
            match self.park(world, spaces, catalog, key, free) {
                Ok(parked) => {
                    out.parked.push(parked);
                    continue;
                }
                Err(Stuck::NoRoom) => {}
                Err(_) => continue,
            }
            let Some(pose) = self.pose(key) else { continue };
            for (p, block) in spaces.remove(key).map_or_else(Vec::new, |s| s.cells()) {
                let at = pose.point_out(cell(p).map(|v| f64::from(v) + 0.5));
                let at = at.map(|v| v as f32);
                out.lost.push(Lost {
                    block,
                    at,
                    from: (key, p),
                });
            }
            if let Some(State::Live(id)) = self.berths.remove(&key).map(|b| b.state) {
                self.physics.remove(id);
            }
        }
        out
    }
}

/// 转正时绕着哪一格：核心，没有核心就用范围的正中。
fn pivot(b: &Berth) -> Cell3 {
    let (lo, hi) = b.bounds;
    b.core
        .map_or(std::array::from_fn(|i| (lo[i] + hi[i]).div_euclid(2)), cell)
}

/// 最接近当前朝向的直角。车头竖直朝天时改看左右方向。
fn nearest(pose: &Pose) -> Heading {
    let ahead = pose.way_out([0.0, 0.0, -1.0]);
    let side = pose.way_out([1.0, 0.0, 0.0]);
    let flat = |v: [f64; 3]| v[0].hypot(v[2]);
    let to = if flat(ahead) >= 0.5 {
        Heading::toward(ahead[0] as f32, ahead[2] as f32)
    } else {
        // 右边朝哪，车头就在它左手边。
        Heading::toward(side[2] as f32, -side[0] as f32)
    };
    // `turn` 把某个朝向转到 -z，这里要反过来，把 -z 转到那个朝向。
    match to {
        Heading::East => Heading::West,
        Heading::West => Heading::East,
        same => same,
    }
}

/// 依次试的偏移：先原地和上下，再往四周挪一格。
fn tries() -> impl Iterator<Item = Cell3> {
    let around = [
        [0, 0],
        [1, 0],
        [-1, 0],
        [0, 1],
        [0, -1],
        [1, 1],
        [1, -1],
        [-1, 1],
        [-1, -1],
    ];
    around
        .into_iter()
        .flat_map(|[x, z]| [0, 1, -1, 2, 3].map(|y| [x, y, z]))
}
