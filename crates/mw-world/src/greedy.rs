//! 合并面网格：同一方向、同一层里属性相同的相邻面合成一个矩形。
//! 四角遮蔽与光照不一致的面不合并，保证画面与逐面网格一致。
//!
//! 分三步：`cull` 用位运算得出露出的面，`shade` 只给这些面算遮蔽和光照，
//! 这里再按行合并。`cube_quads` 给出的是矩形而不是顶点，换几何格式时从它接。

use crate::block::BlockRegistry;
use crate::bushy::mesh_bushy;
use crate::coords::{ChunkPos, Face};
use crate::cover::mesh_cover;
use crate::cull::{ones, FaceRows, S};
use crate::face::{emit_quad, inner_leaf, FaceInfo, Sampler};
use crate::face_buf::STRIDE;
use crate::finish::MeshDetail;
use crate::look::{class, Look};
use crate::mesh::{ChunkMesh, ChunkMesher, FLAG_EMISSIVE};
use crate::shade::LightSums;
use crate::special::mesh_special;
use crate::world::BlockAccess;

/// 合并面网格生成器：同一层里属性相同的相邻面合成一个矩形，结果与逐面网格一致。
#[derive(Clone, Copy, Debug, Default)]
pub struct GreedyMesher;

/// 合并出的一个矩形。同一方向的矩形连续给出，方向按 [`Face::ALL`] 的次序。
pub(crate) struct Quad<'a> {
    /// 起点格的区块内坐标。
    pub(crate) local: [i32; 3],
    pub(crate) face: Face,
    pub(crate) info: &'a FaceInfo,
    pub(crate) translucent: bool,
    /// 沿 u、v 轴的格数。
    pub(crate) size: [i32; 2],
}

/// 顶面在 [`Face::ALL`] 里的下标。
const TOP: usize = 2;

/// 一格的面信息，并记录是否半透明（决定输出到哪一组）。
type Cell = (FaceInfo, bool);

const BLANK: Cell = (
    FaceInfo {
        texture: 0,
        flags: 0,
        ao: [0; 4],
        sky: [0; 4],
        block: [0; 4],
        tint: [[0; 3]; 4],
    },
    false,
);

/// 一层里各格的面信息，只有露出的格子有意义。
type Layer = [[Cell; S]; S];

/// 六个方向上露出的整方块面，次序同 [`Face::ALL`]。
pub(crate) struct Exposed {
    rows: [FaceRows; 6],
    /// 总面数，即矩形数的上限。
    pub(crate) count: usize,
}

impl Exposed {
    pub(crate) fn find(s: &Sampler) -> Exposed {
        let mut rows = [[[0; S]; S]; 6];
        let found = rows.iter_mut().enumerate();
        let count = found.map(|(fi, rows)| s.exposed(fi, rows)).sum();
        Exposed { rows, count }
    }
}

/// 按固定次序给出 `s` 的区块里全部整方块面的合并矩形。
pub(crate) fn cube_quads(s: &Sampler, mut exposed: Exposed, mut emit: impl FnMut(Quad)) {
    if exposed.count == 0 {
        return;
    }
    let mut cells: Layer = [[BLANK; S]; S];
    let sums = LightSums::new(&s.buf, &s.looks);
    for (fi, face) in Face::ALL.into_iter().enumerate() {
        let (n, u, v) = face.axes();
        let axis = |d: [i32; 3]| d.iter().position(|&c| c != 0).unwrap();
        let axes = [axis(n), axis(u), axis(v)];
        for (layer, rows) in exposed.rows[fi].iter_mut().enumerate() {
            for (j, row) in rows.iter().enumerate() {
                for i in ones(u32::from(*row)) {
                    cells[j][i] = cube_face(s, &sums, fi, axes, [layer, i, j]);
                }
            }
            merge(rows, &cells, |i, j, w, h| {
                let (info, translucent) = &cells[j][i];
                let mut local = [0; 3];
                for (a, at) in axes.into_iter().zip([layer, i, j]) {
                    local[a] = at as i32;
                }
                emit(Quad {
                    local,
                    face,
                    info,
                    translucent: *translucent,
                    size: [w as i32, h as i32],
                });
            });
        }
    }
}

/// 一个露出的面的属性。`at` 为沿 `axes`（法线、u、v）三轴的区块内坐标。
#[inline]
fn cube_face(s: &Sampler, sums: &LightSums, fi: usize, axes: [usize; 3], at: [usize; 3]) -> Cell {
    let index: usize = axes.iter().zip(at).map(|(&a, c)| (c + 1) * STRIDE[a]).sum();
    let step = axes.map(|a| STRIDE[a]);
    let front = if fi % 2 == 0 {
        index + step[0]
    } else {
        index - step[0]
    };
    let look = |i: usize| &s.looks[s.buf.codes()[i] as usize];
    let me = look(index);
    // 连坡：侧面外侧低一格也开了此项时改用顶面贴图，同 `finish::face_texture`。
    let joined = me.joins_slope && axes[0] != 1 && look(front - STRIDE[1]).joins_slope;
    let c = sums.corners(front, step[1], step[2]);
    let inner = me.has(class::BUSHY) && look(front).has(class::BUSHY);
    let plain = if fi == TOP { me.top_flags } else { me.flags };
    let info = FaceInfo {
        texture: match &me.joins {
            Some(joins) => joins.tile(Face::ALL[fi], |d| {
                let step: isize = (0..3).map(|a| d[a] as isize * STRIDE[a] as isize).sum();
                let codes = s.buf.codes();
                codes[index.wrapping_add_signed(step)] == codes[index]
            }),
            None => me.textures[if joined { TOP } else { fi }],
        },
        flags: plain | inner_leaf(inner, plain & FLAG_EMISSIVE != 0),
        ao: c.ao,
        sky: c.sky,
        block: c.block,
        tint: [s.tint_at(front); 4],
    };
    (info, me.has(class::TRANSLUCENT))
}

/// 逐行取最左的面，先向右再向下扩成矩形，取走的面从 `rows` 里清掉。
fn merge(rows: &mut [u16; S], cells: &Layer, mut emit: impl FnMut(usize, usize, usize, usize)) {
    for j in 0..S {
        while rows[j] != 0 {
            let i = rows[j].trailing_zeros() as usize;
            let first = &cells[j][i];
            let (mut w, mut h) = (1, 1);
            if first.0.uniform() {
                let fits = |j: usize, i: usize| cells[j][i] == *first;
                while i + w < S && (rows[j] >> (i + w)) & 1 == 1 && fits(j, i + w) {
                    w += 1;
                }
                let span = span(i, w);
                while j + h < S && rows[j + h] & span == span && (i..i + w).all(|i| fits(j + h, i))
                {
                    h += 1;
                }
            }
            for row in &mut rows[j..j + h] {
                *row &= !span(i, w);
            }
            emit(i, j, w, h);
        }
    }
}

/// 从第 `i` 位起连续 `w` 位。
fn span(i: usize, w: usize) -> u16 {
    (((1u32 << w) - 1) << i) as u16
}

/// 不用采样就能断定没有网格：区块里只有看不见的方块，
/// 或自己与六个邻区都是互相遮死的整方块。
fn draws_nothing(world: &dyn BlockAccess, registry: &dyn BlockRegistry, chunk: ChunkPos) -> bool {
    let Some(own) = world.chunk_ref(chunk) else {
        return false;
    };
    if own
        .present()
        .all(|id| Look::new(registry, id).draws_nothing())
    {
        return true;
    }
    own.present().all(|id| Look::new(registry, id).seals())
        && Face::ALL.into_iter().all(|face| {
            world.chunk_ref(chunk.neighbor(face)).is_some_and(|c| {
                c.present()
                    .all(|id| registry.face_occludes(id, face.opposite()))
            })
        })
}

impl ChunkMesher for GreedyMesher {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        let mut out = ChunkMesh::default();
        if draws_nothing(world, registry, chunk) {
            return out;
        }
        let s = Sampler::new(world, registry, chunk).with_detail(detail);
        let exposed = Exposed::find(&s);
        // 多数面合并不了，按面数一次留够，免得边写边搬。
        out.opaque.vertices.reserve(4 * exposed.count);
        out.opaque.indices.reserve(6 * exposed.count);
        cube_quads(&s, exposed, |q| {
            let target = if q.translucent {
                &mut out.translucent
            } else {
                &mut out.opaque
            };
            emit_quad(target, q.local, q.face, q.info, q.size[0], q.size[1]);
        });
        mesh_special(&s, chunk, &mut out);
        if detail.bushy_leaves {
            mesh_bushy(&s, chunk, &mut out.opaque);
        }
        mesh_cover(&s, chunk, detail.cover, &mut out.opaque);
        out
    }
}
