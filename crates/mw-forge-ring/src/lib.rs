//! 熔星炉外面能走人的大环：摆在哪、怎么转、铺什么方块。单机和服务端共用，两边长得一样。
//! `/ring` 的现成花园大环也在这里（[`GardenRing`]、[`decorate`]）。
//!
//! 环心、朝向由控制器的位置和朝向算出，角度只看游戏时间，所以不用存，也不用商量。
//! 本包只算和铺，由宿主放上和收走；控制器拆掉后环还要不要留见 [`Orphans`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod deck;
mod garden;
mod orphans;
mod owner;

pub use garden::{decorate, GardenRing};
use mw_motion::{Drive, Quat, Seat};
use mw_ring::RingShape;
use mw_space_store::{Space, Wrap};
use mw_space_walk::Ring;
use mw_structure::star_forge_blueprint::STAR_FORGE_CORE;
pub use mw_structure::star_forge_blueprint::STAR_FORGE_ID;
pub use mw_structure::Facing;
use mw_world::{BlockId, BlockPos, BlockRegistry, Shape};
pub use orphans::Orphans;
pub use owner::{decode_owner, encode_owner, Owner, Upkeep};

/// 转一圈多少秒。中线约每秒 2 格，从静止的登环桥上踏得上去。
pub const LAP_SECONDS: f64 = 240.0;

/// 一座成形的熔星炉。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forge {
    /// 控制器位置。
    pub controller: BlockPos,
    /// 控制器朝向。
    pub facing: Facing,
}

impl Forge {
    /// 它的环怎么摆、怎么转。
    #[must_use]
    pub fn ring(self) -> Ring {
        // 环心就是炉心那格的正中；蓝图里环轴朝 z，跟着整机转。
        let core = self.controller.offset(self.facing.rotate(STAR_FORGE_CORE));
        let [x, _, z] = self.facing.rotate([0, 0, 1]);
        Ring {
            seat: Seat {
                at: [core.x, core.y, core.z].map(|v| f64::from(v) + 0.5),
                turn: Quat::about([0.0, 1.0, 0.0], f64::from(x).atan2(f64::from(z))),
            },
            drive: Drive::steady(0, 0.0, 1.0 / LAP_SECONDS),
        }
    }

    /// 反过来由控制器和它的环认出整座炉子；不是熔星炉的环时没有。
    #[must_use]
    pub fn of_ring(controller: BlockPos, ring: &Ring) -> Option<Self> {
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3);
        let axis = ring.seat.turn.apply(Ring::AXIS);
        let all = Facing::ALL.map(|facing| Self { controller, facing });
        all.into_iter().find(|forge| {
            let seat = forge.ring().seat;
            near(seat.at, ring.seat.at) && near(seat.turn.apply(Ring::AXIS), axis)
        })
    }
}

/// 大环空间首尾相接的尺寸（熔星炉外环保持旧版 480×80 几何以对齐登环桥）。
#[must_use]
pub fn wrap() -> Option<Wrap> {
    let shape = RingShape::legacy();
    Wrap::new(shape.along(), shape.around())
}

/// 按给定环形状铺上三层表皮，从最上面一层起。
pub fn pave_shape(space: &mut Space, shape: RingShape, skin: [BlockId; 3]) {
    for (depth, block) in (1..).zip(skin) {
        for u in 0..shape.along() as i32 {
            for s in 0..shape.around() as i32 {
                space.set(BlockPos::new(u, -depth, s), block);
            }
        }
    }
}

/// 给熔星炉大环铺上三层表皮，从最上面一层起。
pub fn pave(space: &mut Space, skin: [BlockId; 3]) {
    pave_shape(space, RingShape::legacy(), skin);
}

/// 给空的大环铺上熔星炉的甲板、灯带、舱口和护栏。
///
/// # Errors
///
/// 内容里缺少表皮的方块时返回缺哪个，此时什么也没铺。
pub fn furnish(space: &mut Space, registry: &dyn BlockRegistry) -> Result<(), String> {
    let shape = RingShape::legacy();
    pave_shape(space, shape, deck::skin(registry)?);
    for (at, block) in deck::fittings(shape, registry) {
        space.set(at, block);
    }
    Ok(())
}

/// 这种方块能不能放在环上：会流、会落、要后台运转的，以及多盒子模型（机器、管线）都还不行。
///
/// 箱子、熔炉和工作台由宿主另外放行，因为里面的东西归宿主保管。
#[must_use]
pub fn takes(registry: &dyn BlockRegistry, block: BlockId) -> bool {
    registry.def(block).is_some_and(|d| {
        !d.usable
            && !d.liquid
            && !d.falling
            && d.fluid.is_none()
            && !matches!(d.shape, Shape::Parts(_))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_axis_follows_the_facing() {
        for facing in Facing::ALL {
            let forge = Forge {
                controller: BlockPos::new(3, 4, 5),
                facing,
            };
            let axis = forge.ring().seat.turn.apply(Ring::AXIS);
            let want = facing.rotate([0, 0, 1]);
            for i in 0..3 {
                assert!((axis[i] - f64::from(want[i])).abs() < 1e-9, "{axis:?}");
            }
            assert_eq!(Forge::of_ring(forge.controller, &forge.ring()), Some(forge));
            let elsewhere = BlockPos::new(0, 0, 0);
            assert_eq!(Forge::of_ring(elsewhere, &forge.ring()), None);
        }
    }
}
