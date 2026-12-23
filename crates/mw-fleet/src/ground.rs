//! 把世界方块说成物理要的地形。
use crate::catalog::Catalog;
use mw_motion::Pose;
use mw_vehicle::{Cell3, Ground};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, CHUNK_SIZE};

/// 能逐块取到区块的世界都行：单机是整个世界，服务端是地形快照。
pub(crate) struct Land<'a, W: ?Sized> {
    pub world: &'a W,
    pub catalog: &'a Catalog,
}

pub(crate) fn pos([x, y, z]: Cell3) -> BlockPos {
    BlockPos::new(x, y, z)
}

pub(crate) fn cell(p: BlockPos) -> Cell3 {
    [p.x, p.y, p.z]
}

impl<W: BlockAccess + ?Sized> Land<'_, W> {
    fn block(&self, at: Cell3) -> Option<BlockId> {
        self.world.block(pos(at))
    }

    fn liquid(&self, at: Cell3) -> bool {
        self.block(at).is_some_and(|b| self.catalog.liquid(b))
    }
}

impl<W: BlockAccess + ?Sized> Ground for Land<'_, W> {
    /// 没加载的地方当实心，载具不会掉出尚未生成的地面。
    fn solid(&self, at: Cell3) -> bool {
        self.block(at).is_none_or(|b| self.catalog.solid(b))
    }

    fn toughness(&self, at: Cell3) -> f32 {
        self.block(at)
            .map_or(f32::MAX, |b| self.catalog.toughness(b))
    }

    /// 自己泡在水里就往上找液面，否则往下找最近的一片水。
    fn water(&self, [x, y, z]: Cell3, reach: i32) -> Option<f32> {
        let top = if self.liquid([x, y, z]) {
            (y..y + 256).find(|&y| !self.liquid([x, y + 1, z]))?
        } else {
            (y - reach..y)
                .rev()
                .take_while(|&y| self.block([x, y, z]).is_some())
                .find(|&y| self.liquid([x, y, z]))?
        };
        Some(top as f32 + 1.0)
    }

    fn empty(&self, lo: Cell3, hi: Cell3) -> bool {
        // 物理按区块大小来问，两头落在同一个区块里。
        let (a, b) = (pos(lo).chunk(), pos(hi).chunk());
        a == b && self.world.chunk_ref(a).is_some() && self.world.is_uniform_air(a)
    }
}

/// 载具外面两格以内的区块是不是都加载了。
pub(crate) fn loaded<W: BlockAccess + ?Sized>(
    world: &W,
    pose: &Pose,
    (lo, hi): (Cell3, Cell3),
) -> bool {
    let corners: [[f64; 3]; 8] = std::array::from_fn(|i| {
        let pick = |k: usize| {
            if i >> k & 1 == 0 {
                f64::from(lo[k]) - 2.0
            } else {
                f64::from(hi[k]) + 3.0
            }
        };
        pose.point_out([pick(0), pick(1), pick(2)])
    });
    let edge = |k: usize, f: fn(f64, f64) -> f64| {
        let v = corners.iter().map(|c| c[k]).reduce(f).unwrap_or(0.0);
        (v.floor() as i32).div_euclid(CHUNK_SIZE)
    };
    let [x, y, z] = [0, 1, 2].map(|k| edge(k, f64::min)..=edge(k, f64::max));
    x.into_iter().all(|x| {
        y.clone().all(|y| {
            z.clone()
                .all(|z| world.chunk_ref(ChunkPos::new(x, y, z)).is_some())
        })
    })
}

/// 一个范围摆在世界里时碰到的区块。
pub(crate) fn footprint(pose: &Pose, (lo, hi): (Cell3, Cell3)) -> impl Iterator<Item = ChunkPos> {
    let corners: [[f64; 3]; 8] = std::array::from_fn(|i| {
        let pick = |k: usize| {
            if i >> k & 1 == 0 {
                f64::from(lo[k])
            } else {
                f64::from(hi[k]) + 1.0
            }
        };
        pose.point_out([pick(0), pick(1), pick(2)])
    });
    let [x, y, z] = [0, 1, 2].map(|k| {
        let edge = |f: fn(f64, f64) -> f64| {
            let v = corners.iter().map(|c| c[k]).reduce(f).unwrap_or(0.0);
            (v.floor() as i32).div_euclid(CHUNK_SIZE)
        };
        edge(f64::min)..=edge(f64::max)
    });
    x.flat_map(move |x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| ChunkPos::new(x, y, z)))
    })
}
