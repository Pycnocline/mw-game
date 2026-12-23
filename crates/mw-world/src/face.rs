//! 单个面的顶点属性计算与四边形输出，逐面与合并面两种网格生成器共用。

use crate::block::{BlockId, BlockRegistry, AIR, WHITE};
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::cull::{FaceRows, Masks};
use crate::face_buf::NeighborBuf;
use crate::finish::{face_texture, MeshDetail};
use crate::look::Look;
use crate::mesh::{
    MeshData, Vertex, FLAG_EMISSIVE, FLAG_INNER_LEAF, FLAG_LIQUID_SURFACE, FLAG_WAVING,
};
use crate::tint::TintField;
use crate::world::{BlockAccess, Light};

/// 树叶之间的面要带的标志，见 [`FLAG_INNER_LEAF`]。
pub(crate) fn inner_leaf(inner: bool, glows: bool) -> u8 {
    if inner && !glows {
        FLAG_INNER_LEAF
    } else {
        0
    }
}

/// 一个面的全部可见属性。两个面此结构相等，且 [`FaceInfo::uniform`]，才能合并。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceInfo {
    /// 纹理槽位，逻辑编号，渲染器映射到图集。
    pub texture: u32,
    /// 顶点标志位，取值见 `mesh` 模块的 `FLAG_*` 常量。
    pub flags: u8,
    /// 四角环境遮蔽等级，0..=3，3 最暗。
    pub ao: [u8; 4],
    /// 四角天光，0..=255，即 0..=15 的平均值乘 17。
    pub sky: [u8; 4],
    /// 四角方块光，0..=255，即 0..=15 的平均值乘 17。
    pub block: [u8; 4],
    /// 四角的方块光色调。
    pub tint: [[u8; 3]; 4],
}

impl FaceInfo {
    /// 四角遮蔽与光照都相同。只有这样的面合并后插值才与逐格一致。
    pub fn uniform(&self) -> bool {
        let same = |a: &[u8; 4]| a.iter().all(|&v| v == a[0]);
        same(&self.ao)
            && same(&self.sky)
            && same(&self.block)
            && self.tint.iter().all(|t| *t == self.tint[0])
    }
}

/// 读取世界与注册表的上下文（含 18³ 扁平邻域缓冲）。
pub struct Sampler<'a> {
    /// 世界读取接口。
    pub world: &'a dyn BlockAccess,
    /// 方块属性查询接口。
    pub registry: &'a dyn BlockRegistry,
    /// 光色采样场。
    pub tint: TintField,
    pub(crate) buf: NeighborBuf,
    /// 邻域里各种方块的画法，下标为 `buf` 的代号。
    pub(crate) looks: Vec<Look>,
    pub(crate) masks: Masks,
    detail: MeshDetail,
}

impl<'a> Sampler<'a> {
    /// 为 `chunk` 的网格准备采样上下文。
    pub fn new(
        world: &'a dyn BlockAccess,
        registry: &'a dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> Self {
        let tint = TintField::collect(world, registry, chunk);
        let buf = NeighborBuf::collect(world, chunk);
        let looks: Vec<Look> = buf.ids().iter().map(|&b| Look::new(registry, b)).collect();
        let masks = Masks::new(&buf, &looks);
        Sampler {
            world,
            registry,
            tint,
            buf,
            looks,
            masks,
            detail: MeshDetail::default(),
        }
    }

    /// 换用别的细节选择。
    pub fn with_detail(mut self, detail: MeshDetail) -> Self {
        self.detail = detail;
        self
    }
}

impl Sampler<'_> {
    /// 该格的方块编号；邻域缓冲缺省时取世界，未加载按空气。
    #[inline]
    pub fn block(&self, p: BlockPos) -> BlockId {
        self.buf
            .block(p)
            .unwrap_or_else(|| self.world.block(p).unwrap_or(BlockId(0)))
    }

    /// 该格的光照（天光与方块光）。
    #[inline]
    pub fn light(&self, p: BlockPos) -> Light {
        self.buf.light(p).unwrap_or_else(|| self.world.light(p))
    }

    /// 该格的方块是否不透明。
    #[inline]
    pub fn opaque(&self, p: BlockPos) -> bool {
        self.registry.is_opaque(self.block(p))
    }

    /// 是不是开了叶簇画法的树叶。
    #[inline]
    pub(crate) fn is_bushy(&self, id: BlockId) -> bool {
        self.registry
            .def(id)
            .is_some_and(|d| d.finish.bushy.is_some())
    }

    /// 本区块朝 `Face::ALL[fi]` 露出的全部整方块面，返回面数。
    pub(crate) fn exposed(&self, fi: usize, out: &mut FaceRows) -> usize {
        let hide = self.detail.bushy_leaves;
        let real = |p| self.world.real_block(p);
        self.masks
            .exposed(&self.buf, &self.looks, fi, hide, &real, out)
    }

    /// 邻域缓冲里下标为 `i` 的格子的光色。
    #[inline]
    pub(crate) fn tint_at(&self, i: usize) -> [u8; 3] {
        if self.tint.is_plain() {
            WHITE
        } else {
            self.tint.at(self.buf.pos(i))
        }
    }

    /// 方块 `pos` 的 `face` 面是否可见，可见则给出其属性。
    pub fn face_info(&self, pos: BlockPos, face: Face) -> Option<FaceInfo> {
        self.face_info_for(pos, self.block(pos), face)
    }

    /// 已知 `pos` 处方块编号 `id` 时计算 `face` 面属性，避免调用方重复查表。
    ///
    /// 这是逐格的参照写法。[`crate::GreedyMesher`] 批量算同样的结果，改规则时两处一起改，
    /// `tests/greedy_reference_tests.rs` 会逐顶点核对。
    pub fn face_info_for(&self, pos: BlockPos, id: BlockId, face: Face) -> Option<FaceInfo> {
        let r = self.registry;
        if !r.is_visible(id) || r.is_partial(id) || r.fluid(id).is_some() {
            return None;
        }
        let n = self.block(pos.neighbor(face));
        // 冰和玻璃看得穿，挨着粗区块也不能多画侧面，所以看邻居真正是什么。
        let same = r.is_translucent(id)
            && (n == id || (n == AIR && self.world.real_block(pos.neighbor(face)) == Some(id)));
        if r.face_occludes(n, face.opposite()) || same {
            return None;
        }
        // 树冠外层已被叶簇盖住，树叶之间的面看不见，不画可少填很多像素。
        let inner = self.is_bushy(id) && self.is_bushy(n);
        if self.detail.bushy_leaves && inner {
            return None;
        }
        let mut flags = inner_leaf(inner, r.emission(id) > 0);
        if r.is_waving(id) {
            flags |= FLAG_WAVING;
        }
        if r.is_liquid(id) && face == Face::PosY {
            flags |= FLAG_LIQUID_SURFACE;
        }
        if r.emission(id) > 0 {
            flags |= FLAG_EMISSIVE;
        }
        let (nrm, u, v) = face.axes();
        let below_front = || self.block(pos.offset([nrm[0], -1, nrm[2]]));
        let texture = match r.def(id).and_then(|d| d.finish.joins) {
            Some(joins) => joins.tile(face, |d| self.block(pos.offset(d)) == id),
            None => face_texture(r, id, face, below_front),
        };
        let front = pos.offset(nrm);
        let front_opaque = self.opaque(front);
        let front_tint = self.tint.at(front);
        let (mut ao, mut sky, mut block) = ([0u8; 4], [0u8; 4], [0u8; 4]);
        let tint = [front_tint; 4];
        for (k, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
            let (su, sv) = (2 * du - 1, 2 * dv - 1);
            let cell = |a: i32, b: i32| {
                front.offset([
                    u[0] * a + v[0] * b,
                    u[1] * a + v[1] * b,
                    u[2] * a + v[2] * b,
                ])
            };
            let (p_s1, p_s2, p_c) = (cell(su, 0), cell(0, sv), cell(su, sv));
            let (o_s1, o_s2, o_c) = (self.opaque(p_s1), self.opaque(p_s2), self.opaque(p_c));
            let (s1, s2, c) = (o_s1 as u8, o_s2 as u8, o_c as u8);
            ao[k] = if s1 + s2 == 2 { 3 } else { s1 + s2 + c };
            // 光照取面前四格的平均，复用 AO 遮挡结果，不透明格不计。
            let (mut sk, mut bl, mut cnt) = (0u32, 0u32, 0u32);
            for (p, op) in [
                (front, front_opaque),
                (p_s1, o_s1),
                (p_s2, o_s2),
                (p_c, o_c),
            ] {
                if !op {
                    let l = self.light(p);
                    sk += l.sky as u32;
                    bl += l.block as u32;
                    cnt += 1;
                }
            }
            let cnt = cnt.max(1);
            sky[k] = (sk * 17 / cnt) as u8;
            block[k] = (bl * 17 / cnt) as u8;
        }
        Some(FaceInfo {
            texture,
            flags,
            ao,
            sky,
            block,
            tint,
        })
    }
}

/// 输出一个 `w × h` 格的矩形面。`local` 为矩形起点格的区块内坐标，
/// 贴图坐标按方块数从 0 增长到 `w`、`h`，渲染器应让贴图重复平铺。
pub fn emit_quad(
    mesh: &mut MeshData,
    local: [i32; 3],
    face: Face,
    info: &FaceInfo,
    w: i32,
    h: i32,
) {
    let (n, u, v) = face.axes();
    let fi = Face::ALL.iter().position(|&f| f == face).unwrap() as u8;
    let base = mesh.vertices.len() as u32;
    for (k, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
        let mut p = [0f32; 3];
        for a in 0..3 {
            let along_n = if n[a] > 0 { 1 } else { 0 } * n[a].abs();
            p[a] = (local[a] + along_n + u[a] * du * w + v[a] * dv * h) as f32;
        }
        mesh.vertices.push(Vertex {
            pos: p,
            uv: if info.flags & FLAG_LIQUID_SURFACE != 0 {
                [0.; 2]
            } else {
                [(du * w) as f32, (dv * h) as f32]
            },
            face: fi,
            texture: info.texture,
            ao: info.ao[k],
            sky_light: info.sky[k],
            block_light: info.block[k],
            tint: info.tint[k],
            flags: info.flags,
        });
    }
    let ao = info.ao;
    // 沿遮蔽差异较小的对角线切分，避免明暗出现折痕。
    let quad = if ao[0] + ao[2] > ao[1] + ao[3] {
        [1, 2, 3, 1, 3, 0]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    mesh.indices.extend(quad.iter().map(|i| base + i));
}
