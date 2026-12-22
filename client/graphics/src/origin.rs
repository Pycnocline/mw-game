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
use glam::Vec3;
use mw_scene::scene::Cube;
use std::borrow::Cow;

/// 原点的步长，格。是区块边长和体素网格周期的整数倍。
pub const UNIT: i32 = 4096;
/// 相机离原点超过这么远（任一水平轴）才换。留出余量，在边界上来回走不会反复换。
const KEEP: f64 = 6144.;

/// 当前的渲染原点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    /// x、z，单位 [`UNIT`]。
    units: [i32; 2],
}

impl Origin {
    /// 相机在世界里的 `eye` 处时该用的原点；不用换时返回 `None`。
    pub fn follow(self, eye: Vec3) -> Option<Self> {
        let [x, z] = self.blocks();
        let near = |v: f32, at: i32| (f64::from(v) - f64::from(at)).abs() <= KEEP;
        if near(eye.x, x) && near(eye.z, z) {
            return None;
        }
        let pick = |v: f32| (f64::from(v) / f64::from(UNIT)).round() as i32;
        let units = [pick(eye.x), pick(eye.z)];
        (units != self.units).then_some(Self { units })
    }

    /// x、z，单位 [`UNIT`]。
    pub fn units(self) -> [i32; 2] {
        self.units
    }

    /// x、z，格。
    pub fn blocks(self) -> [i32; 2] {
        self.units.map(|v| v.saturating_mul(UNIT))
    }

    /// 从原点到 `self` 挪了多少：`new.since(old)`。减过旧原点的位置再减去它。
    pub fn since(self, old: Self) -> Vec3 {
        let ([x, z], [a, b]) = (self.blocks(), old.blocks());
        Vec3::new((x - a) as f32, 0., (z - b) as f32)
    }

    /// 世界里的点减去原点。相减用双精度。
    pub fn local(self, world: Vec3) -> Vec3 {
        let [x, z] = self.blocks();
        let less = |v: f32, at: i32| (f64::from(v) - f64::from(at)) as f32;
        Vec3::new(less(world.x, x), world.y, less(world.z, z))
    }

    /// 区块坐标减去原点。
    pub fn chunk(self, key: [i32; 3]) -> [i32; 3] {
        let [x, z] = self.blocks().map(|v| v / 16);
        [key[0] - x, key[1], key[2] - z]
    }

    /// [`Self::chunk`] 的反向。
    pub fn world_chunk(self, key: [i32; 3]) -> [i32; 3] {
        let [x, z] = self.blocks().map(|v| v / 16);
        [key[0] + x, key[1], key[2] + z]
    }
}

impl crate::Renderer {
    /// 让渲染原点跟上相机（世界坐标）。宿主每帧送网格、部件这些之前调用；
    /// [`Self::draw`] 也会自己调一次。
    pub fn follow(&mut self, eye: glam::Vec3) {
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
                center: origin.local(c.center.into()).to_array(),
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
            eye: origin.local(frame.eye),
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
        assert_eq!(zero.follow(Vec3::new(6000., 70., -6000.)), None);
        let far = zero.follow(Vec3::new(500_000., 70., -500_000.)).unwrap();
        assert_eq!(far.blocks(), [499_712, -499_712]);
        // 边界附近来回走不换原点。
        assert_eq!(
            far.follow(Vec3::new(499_712. + 6000., 70., -499_712.)),
            None
        );
        assert!(far.local(Vec3::new(500_000., 70., -500_000.)).x.abs() < 4096.);
    }

    #[test]
    fn chunk_keys_round_trip() {
        let far = Origin::default()
            .follow(Vec3::new(1_000_000., 0., -3_000_000.))
            .unwrap();
        let key = [62_501, 4, -187_503];
        assert_eq!(far.world_chunk(far.chunk(key)), key);
        assert_eq!(far.chunk(key)[1], 4);
    }
}
