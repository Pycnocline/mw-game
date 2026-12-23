//! 生成器 v2 地表阶段上下文、遗迹避让掩码与骨架入口。
//!
//! 通过独立上下文 [`SurfaceCtx`] 携带地貌省、入口与避让掩码，
//! 不向 `v1` 的 [`GenCtx`] 增加必填字段。

use crate::access::ChunkAccess;
use crate::generator::{GenCtx, WorldGen};
use crate::palette::Palette;
use crate::portals::PortalSource;
use crate::province::ProvinceSource;

/// 地表避让掩码：用于让新地貌/入口避开遗迹或其他固定结构，无需依赖上层包。
pub trait ExclusionMask: Send + Sync {
    /// 若以 `(x, z)` 为圆心、半径 `radius` 的地表范围需避让，返回 `true`。
    fn excludes_surface(&self, x: i64, z: i64, radius: i64) -> bool;
}

/// 不避让任何地表位置的默认掩码。
#[derive(Clone, Copy, Debug, Default)]
pub struct NoExclusion;

impl ExclusionMask for NoExclusion {
    fn excludes_surface(&self, _x: i64, _z: i64, _radius: i64) -> bool {
        false
    }
}

/// 生成器 v2 地表阶段的只读上下文。
pub struct SurfaceCtx<'a> {
    /// 基础只读生成上下文（复用 `v1` 契约，无额外必填字段）。
    pub gen: &'a GenCtx<'a>,
    /// 地貌省只读来源。
    pub provinces: &'a dyn ProvinceSource,
    /// 地表-地下入口只读来源。
    pub portals: &'a dyn PortalSource,
    /// 外部结构地表避让掩码。
    pub exclusions: &'a dyn ExclusionMask,
}

/// 生成器 v2 地表扩展阶段：只能读上下文并写当前区块，必须是坐标纯函数。
pub trait StageV2: Send + Sync {
    /// 阶段名称。
    fn name(&self) -> &'static str;
    /// 在 `ctx` 下对 `chunk` 执行 v2 阶段写入。
    fn apply_v2(&self, ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess);
}

impl WorldGen {
    /// 创建生成器 `v2` 的波次 1 骨架实例。
    ///
    /// 在后续波次接入 `StageV2` 地形与洞穴原型前，沿用 [`Self::standard`] 阶段表，
    /// 保证与 `v1` 并行注册时行为可预测、零未完成几何。
    pub fn standard_v2(seed: i64, palette: Palette) -> Self {
        Self::standard(seed, palette)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{digest, Slab};
    use crate::portals::NoPortals;
    use crate::province::StandardProvinces;
    use mw_world::{ChunkPos, Registry, AIR};

    struct NoopStageV2;

    impl StageV2 for NoopStageV2 {
        fn name(&self) -> &'static str {
            "noop-v2"
        }

        fn apply_v2(&self, ctx: &SurfaceCtx, _chunk: &mut dyn ChunkAccess) {
            assert!(!ctx.exclusions.excludes_surface(0, 0, 8));
        }
    }

    #[test]
    fn surface_ctx_and_standard_v2_skeleton_work() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let v1 = WorldGen::standard(42, palette.clone());
        let v2 = WorldGen::standard_v2(42, palette);
        let pos = ChunkPos::new(0, 3, 0);
        assert_eq!(digest(&v1.chunk(pos)), digest(&v2.chunk(pos)));

        let gen_ctx = v2.ctx();
        let ctx = SurfaceCtx {
            gen: &gen_ctx,
            provinces: &StandardProvinces,
            portals: &NoPortals,
            exclusions: &NoExclusion,
        };
        let mut slab = Slab::new(pos, AIR);
        NoopStageV2.apply_v2(&ctx, &mut slab);
    }
}
