//! 动态网格里的一个面：平行四边形、贴图和受光。
use super::super::layers::LayerTable;
use glam::{Mat4, Vec3};
use mw_scene::voxel::vertex::{flags, ChunkVertex, RING_FIRST};
use mw_scene::voxel::ChunkMesh;

/// 比这还小的面看不见，也算不出朝向，面积，格²。
const TINY: f32 = 1e-9;

#[derive(Clone, Copy, Debug)]
pub(super) struct Quad {
    /// 一个角，和从它出发的两条边。
    pub at: Vec3,
    pub sides: [Vec3; 2],
    /// 三个角的贴图坐标，单位看标志；第一个是 `at`，后两个在两条边的另一头。
    uv: [[u8; 2]; 3],
    tile: u16,
    /// 方块光、天光。
    light: [u8; 2],
    ao: u8,
    flags: u8,
}

impl Quad {
    /// 中心到 `p` 的距离的平方。
    pub fn away(&self, p: Vec3) -> f32 {
        self.middle().distance_squared(p)
    }

    pub fn middle(&self) -> Vec3 {
        self.at + (self.sides[0] + self.sides[1]) * 0.5
    }

    /// 换到 `to` 的坐标里。
    pub fn moved(&self, to: &Mat4) -> Self {
        Self {
            at: to.transform_point3(self.at),
            sides: self.sides.map(|s| to.transform_vector3(s)),
            ..*self
        }
    }

    /// 包住它的盒子。
    pub fn bounds(&self) -> [Vec3; 2] {
        let [a, b] = self.sides;
        let corners = [self.at + a, self.at + b, self.at + a + b];
        corners
            .into_iter()
            .fold([self.at; 2], |[lo, hi], p| [lo.min(p), hi.max(p)])
    }

    /// 显卡上的三项，着色器按同样的顺序拆。
    pub fn packed(&self) -> [[u32; 4]; 3] {
        let row = |v: Vec3, last: [u8; 4]| {
            let [x, y, z] = v.to_array().map(f32::to_bits);
            [x, y, z, u32::from_le_bytes(last)]
        };
        let [low, high] = self.tile.to_le_bytes();
        let [[u, v], [ua, va], [ub, vb]] = self.uv;
        let [block, sky] = self.light;
        [
            row(self.at, [low, high, self.flags, self.ao]),
            row(self.sides[0], [u, v, ua, va]),
            row(self.sides[1], [ub, vb, block, sky]),
        ]
    }
}

/// 网格里的面。每六个索引是一个四边形的才收，动态网格都是这么拼的。
pub(super) fn of_mesh<'a>(
    mesh: &'a ChunkMesh,
    layers: &'a LayerTable,
) -> impl Iterator<Item = Quad> + 'a {
    let part = &mesh.opaque;
    let origin = Vec3::from(mesh.key.map(|k| (k * 16) as f32));
    // 查一遍要看完全部索引，整块只查一次：每个面都查的话，几千个面的格子一上传就卡住。
    let indices: &[u32] = if part.is_valid() { &part.indices } else { &[] };
    indices.chunks_exact(6).filter_map(move |i| {
        // 两个三角形共用一条对角线，不论从哪个角数起。
        if i[3] != i[0] || i[4] != i[2] {
            return None;
        }
        let corner = |k: usize| part.vertices.get(i[k] as usize);
        of_corners([corner(0)?, corner(1)?, corner(5)?], origin, layers)
    })
}

/// `a` 是一个角，`b`、`d` 是和它相邻的两个角，从外面看逆时针。
fn of_corners([a, b, d]: [&ChunkVertex; 3], origin: Vec3, layers: &LayerTable) -> Option<Quad> {
    let at = Vec3::from(a.pos);
    let sides = [b, d].map(|v| Vec3::from(v.pos) - at);
    // 火苗的形状由着色器现画，弯在大环上的面朝向随位置变，都不是一块平板。
    let odd = flags::is_flame(a.flags) || a.normal >= RING_FIRST;
    if odd || sides[0].cross(sides[1]).length_squared() < TINY * TINY {
        return None;
    }
    Some(Quad {
        at: at + origin,
        sides,
        uv: [a, b, d].map(|v| [v.u, v.v]),
        tile: layers.layer(a.tile),
        light: [a.block_light, a.sky_light],
        ao: a.ao,
        flags: a.flags,
    })
}
