//! 方块画法小表：把网格器要反复查的注册表属性，按邻域里出现过的方块各算一次。
//!
//! 邻域缓冲给每种方块一个从 0 起的代号，下标即代号。内层循环只查表，不再逐格分派注册表接口。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::Face;
use crate::finish::Joins;
use crate::mesh::{FLAG_EMISSIVE, FLAG_LIQUID_SURFACE, FLAG_WAVING};

/// 六个方向都遮住时的 [`Look::occludes`]。
const ALL_FACES: u8 = 0b11_1111;

/// 每格的性质，一位一种。[`crate::cull::Masks`] 把它们转成按行的位图。
pub(crate) mod class {
    /// 走整方块面这条路径：可见、整格、不是流体。
    pub(crate) const CUBE: u8 = 0;
    /// 不透明，计入环境遮蔽并挡住光照取样。
    pub(crate) const OPAQUE: u8 = 1;
    /// 六个方向都整面遮住邻格。
    pub(crate) const OCCLUDES: u8 = 2;
    /// 只遮住部分方向，要查 [`super::Look::occludes`]。
    pub(crate) const OCCLUDES_SOME: u8 = 3;
    /// 半透明。
    pub(crate) const TRANSLUCENT: u8 = 4;
    /// 开了叶簇画法。
    pub(crate) const BUSHY: u8 = 5;
    /// 流体与不规则形状，由 [`crate::special`] 逐格输出。
    pub(crate) const SPECIAL: u8 = 6;
    /// 有叶簇、花瓣或装饰草这类只在近处画的面片。
    pub(crate) const NEAR: u8 = 7;
    /// 以上性质的种数。
    pub(crate) const COUNT: usize = 8;
}

/// 一种方块的画法。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    /// 性质位，见 [`class`]。
    pub(crate) class: u8,
    /// 整面遮住哪些方向，第 i 位对应 `Face::ALL[i]`。
    pub(crate) occludes: u8,
    /// 除顶面外各面的顶点标志。
    pub(crate) flags: u8,
    /// 顶面的顶点标志，液体多一位液面。
    pub(crate) top_flags: u8,
    /// 六个面的贴图，未登记的方块为 0。
    pub(crate) textures: [u32; 6],
    /// 是否参与坡面连草。
    pub(crate) joins_slope: bool,
    /// 挨着同种方块时换贴图。
    pub(crate) joins: Option<Joins>,
}

impl Look {
    pub(crate) fn new(r: &dyn BlockRegistry, id: BlockId) -> Look {
        let mut occludes = 0;
        for (i, &face) in Face::ALL.iter().enumerate() {
            occludes |= u8::from(r.face_occludes(id, face)) << i;
        }
        let special = r.fluid(id).is_some() || r.is_partial(id);
        let def = r.def(id);
        let mut bits = 0;
        let mut mark = |on: bool, bit: u8| bits |= u8::from(on) << bit;
        mark(r.is_visible(id) && !special, class::CUBE);
        mark(r.is_opaque(id), class::OPAQUE);
        mark(occludes == ALL_FACES, class::OCCLUDES);
        mark(occludes != 0 && occludes != ALL_FACES, class::OCCLUDES_SOME);
        mark(r.is_translucent(id), class::TRANSLUCENT);
        mark(def.is_some_and(|d| d.finish.bushy.is_some()), class::BUSHY);
        mark(special, class::SPECIAL);
        let near = def.is_some_and(|d| d.finish.near_only() || d.finish.cover.is_some());
        mark(near, class::NEAR);
        let mut flags = 0;
        if r.is_waving(id) {
            flags |= FLAG_WAVING;
        }
        if r.emission(id) > 0 {
            flags |= FLAG_EMISSIVE;
        }
        let surface = if r.is_liquid(id) {
            FLAG_LIQUID_SURFACE
        } else {
            0
        };
        Look {
            class: bits,
            occludes,
            flags,
            top_flags: flags | surface,
            textures: def.map_or([0; 6], |d| d.textures),
            joins_slope: def.is_some_and(|d| d.finish.joins_slope),
            joins: def.and_then(|d| d.finish.joins),
        }
    }

    #[inline]
    pub(crate) fn has(&self, bit: u8) -> bool {
        (self.class >> bit) & 1 == 1
    }

    /// 自己不出任何网格：看不见，也没有特殊画法。
    pub(crate) fn draws_nothing(&self) -> bool {
        !self.has(class::CUBE) && !self.has(class::SPECIAL) && !self.has(class::NEAR)
    }

    /// 只会出整方块面，并且六面都遮住邻格。这样的方块挨在一起时谁都不出面。
    pub(crate) fn seals(&self) -> bool {
        !self.has(class::SPECIAL) && !self.has(class::NEAR) && self.has(class::OCCLUDES)
    }

    /// 是否整面遮住 `Face::ALL[face]` 方向。
    #[inline]
    pub(crate) fn covers(&self, face: usize) -> bool {
        (self.occludes >> face) & 1 == 1
    }
}
