//! 渲染原点：显卡里的坐标一律是“世界坐标减原点”。
//!
//! 单精度在 50 万格处只能分辨 1/32 格，所以大数不进显卡：相机附近挑一个整点作原点，减法在
//! 处理器上做。原点只有水平两轴，是 [`UNIT`] 的整数倍；相机离出生点不远时为零，画面与没有
//! 原点时逐像素相同。
//!
//! 约定：
//! - [`crate::Renderer`] 和 [`crate::voxel::VoxelRenderer`] 的公开接口照旧收世界坐标，换算在里面做。
//! - [`crate::effect::FrameInputs`] 里的 `eye`、`eye_proj` 是减过原点的，`origin` 给出原点。
//! - 着色器里的 `g.origin.xz` 是以 [`UNIT`] 为单位的整数：世界位置 = `origin * 4096 + p`。
//!   按绝对位置生成的图案，格子编号用整数加上 `origin * 每 4096 格的格数`（允许回绕）。
use crate::Frame;
use glam::{DVec3, Vec3};
use mw_scene::scene::Cube;
use std::borrow::Cow;

/// 原点的步长，格。是区块边长和体素网格周期的整数倍。
pub const UNIT: i64 = 4096;
/// 相机离原点超过这么远（任一水平轴）才换。留出余量，在边界上来回走不会反复换。
const KEEP: f64 = 6144.;

/// 当前的渲染原点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    /// x、z，单位 [`UNIT`]。
    units: [i64; 2],
}

impl Origin {
    /// 相机在世界里的 `eye` 处时该用的原点；不用换时返回 `None`。
    pub fn follow(self, eye: DVec3) -> Option<Self> {
        let [x, z] = self.blocks();
        let near = |v: f64, at: i64| (v - at as f64).abs() <= KEEP;
        if near(eye.x, x) && near(eye.z, z) {
            return None;
        }
        let pick = |v: f64| (v / UNIT as f64).round() as i64;
        let units = [pick(eye.x), pick(eye.z)];
        (units != self.units).then_some(Self { units })
    }

    /// x、z，单位 [`UNIT`]。
    pub fn units(self) -> [i64; 2] {
        self.units
    }

    /// 写入着色器 `g.origin.xz` 的单位坐标（`i32`，1e11 格约 2441 万，远小于上限）。
    pub fn shader_units(self) -> [i32; 2] {
        self.units
            .map(|v| i32::try_from(v).expect("render origin unit exceeds i32 range"))
    }

    /// x、z，格。
    pub fn blocks(self) -> [i64; 2] {
        self.units.map(|v| v.saturating_mul(UNIT))
    }

    /// 从旧原点到 `self` 挪了多少格：`new.since(old)`。减过旧原点的位置再减去它。
    pub fn since(self, old: Self) -> DVec3 {
        let ([x, z], [a, b]) = (self.blocks(), old.blocks());
        DVec3::new((x - a) as f64, 0., (z - b) as f64)
    }

    /// 从旧原点到 `self` 挪了多少个区块。
    pub fn since_chunks(self, old: Self) -> [i64; 2] {
        let ([x, z], [a, b]) = (self.blocks(), old.blocks());
        [(x - a) / 16, (z - b) / 16]
    }

    /// 世界里的点减去原点，保持双精度。
    pub fn local_dvec3(self, world: DVec3) -> DVec3 {
        let [x, z] = self.blocks();
        DVec3::new(world.x - x as f64, world.y, world.z - z as f64)
    }

    /// 世界里的点减去原点。相减用双精度，完成后才转单精度。
    pub fn local(self, world: DVec3) -> Vec3 {
        self.local_dvec3(world).as_vec3()
    }

    /// 区块坐标减去原点；超出本地 `i32` 范围时返回 `None`。
    pub fn try_chunk(self, key: [i64; 3]) -> Option<[i32; 3]> {
        let [x, z] = self.blocks().map(|v| v / 16);
        Some([
            i32::try_from(key[0].checked_sub(x)?).ok()?,
            i32::try_from(key[1]).ok()?,
            i32::try_from(key[2].checked_sub(z)?).ok()?,
        ])
    }

    /// 区块坐标减去原点。
    pub fn chunk(self, key: [i64; 3]) -> [i32; 3] {
        self.try_chunk(key)
            .expect("chunk key too far from render origin")
    }

    /// [`Self::chunk`] 的反向。
    pub fn world_chunk(self, key: [i32; 3]) -> [i64; 3] {
        let [x, z] = self.blocks().map(|v| v / 16);
        [
            i64::from(key[0]) + x,
            i64::from(key[1]),
            i64::from(key[2]) + z,
        ]
    }
}

impl crate::Renderer {
    /// 让渲染原点跟上相机（世界坐标）。宿主每帧送网格、部件这些之前调用；
    /// [`Self::draw`] 也会自己调一次。
    pub fn follow(&mut self, eye: DVec3) {
        let Some(next) = self.origin.follow(eye) else {
            return;
        };
        let moved = next.since(self.origin);
        self.origin = next;
        if let Some(v) = &mut self.voxel {
            v.rebase(next);
        }
        self.stage.history.shift(moved);
        // 体素网格记着旧原点下的区块，丢掉让装配入口重写。
        self.grid = None;
        // 老场景的方块实例按版本号缓存，上一帧的实例用来算运动。
        self.revision = None;
        self.moving.forget_previous();
    }
}

/// 一帧里的方块实例减去原点后的副本；原点为零时直接借用原来的。
pub(crate) struct Cubes<'a> {
    landscape: Cow<'a, [Cube]>,
    structures: Cow<'a, [Cube]>,
    moving: Cow<'a, [Cube]>,
}

impl<'a> Cubes<'a> {
    pub fn new(origin: Origin, frame: &Frame<'a>) -> Self {
        let local = |cubes: &'a [Cube]| {
            if origin == Origin::default() {
                return Cow::Borrowed(cubes);
            }
            let moved = |c: &Cube| Cube {
                center: origin.local_dvec3(c.center.into()).to_array(),
                ..*c
            };
            Cow::Owned(cubes.iter().map(moved).collect())
        };
        Self {
            landscape: local(frame.landscape),
            structures: local(frame.structures),
            moving: local(frame.moving),
        }
    }

    /// 渲染器各通道看到的一帧。
    pub fn frame<'b>(&'b self, origin: Origin, frame: &Frame<'b>) -> Frame<'b> {
        Frame {
            eye: origin.local_dvec3(frame.eye),
            landscape: &self.landscape,
            structures: &self.structures,
            moving: &self.moving,
            ..*frame
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_zero_near_spawn_and_moves_in_whole_units() {
        let zero = Origin::default();
        assert_eq!(zero.follow(DVec3::new(6000., 70., -6000.)), None);
        let far = zero.follow(DVec3::new(500_000., 70., -500_000.)).unwrap();
        assert_eq!(far.blocks(), [499_712, -499_712]);
        // 边界附近来回走不换原点。
        assert_eq!(
            far.follow(DVec3::new(499_712. + 6000., 70., -499_712.)),
            None
        );
        assert!(far.local(DVec3::new(500_000., 70., -500_000.)).x.abs() < 4096.);
    }

    #[test]
    fn chunk_keys_round_trip() {
        let far = Origin::default()
            .follow(DVec3::new(1_000_000., 0., -3_000_000.))
            .unwrap();
        let key = [62_501, 4, -187_503];
        assert_eq!(far.world_chunk(far.chunk(key)), key);
        assert_eq!(far.chunk(key)[1], 4);
    }

    #[test]
    fn handles_i32_boundary_and_hundred_billion_blocks_exactly() {
        for target in [
            (1i64 << 31) - 4096,
            (1i64 << 31) + 4096,
            -((1i64 << 31) - 4096),
            -((1i64 << 31) + 4096),
            99_900_000_000,
            -99_900_000_000,
        ] {
            let origin = Origin::default()
                .follow(DVec3::new(target as f64, 70., -target as f64))
                .unwrap();
            let [ox, oz] = origin.blocks();
            assert_eq!(ox % UNIT, 0);
            assert_eq!(oz % UNIT, 0);
            assert_eq!(origin.shader_units().map(i64::from), origin.units());
            let local = origin.local(DVec3::new(target as f64 + 0.5, 70., -target as f64 - 0.25));
            assert_eq!(local.x, (target - ox) as f32 + 0.5);
            assert_eq!(local.z, (-target - oz) as f32 - 0.25);
            let key = [target / 16 + 3, 4, -target / 16 - 2];
            assert_eq!(origin.world_chunk(origin.chunk(key)), key);
        }
    }

    #[test]
    fn try_chunk_rejects_out_of_range_keys_without_overflow() {
        let far = Origin::default()
            .follow(DVec3::new(99_900_000_000., 0., 0.))
            .unwrap();
        assert!(far.try_chunk([0, 4, 0]).is_none());
        assert_eq!(far.since_chunks(Origin::default())[0], far.blocks()[0] / 16);
    }
}
