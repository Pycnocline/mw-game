//! 带固定边框的整板：四周是不随板大小变化的窄边，中间随板拉伸。
//!
//! 板的贴图是 16 格网格上画的：外圈各有 [`EDGE`] 格宽的轮廓与亮边（或暗边），中间是平滑的体色。
//! 整板很大时若把整张贴图拉伸，边框会跟着变宽；这里把板切成 3×3 块，四角与四边用贴图的边框部分，
//! 边框在世界里始终是 [`EDGE`] 个方块宽，与单格方块上的边框一样粗，中间一块用贴图的中部拉伸。

use crate::coords::Face;
use crate::face::FaceInfo;
use crate::mesh::{MeshData, Vertex};

/// 边框宽度，单位是方块，也是贴图上边框占整张贴图的比例（16 格网格里的 2 格）。
pub(crate) const EDGE: f32 = 2.0 / 16.0;

/// 输出一块 `w × h` 格的带边框整板，`local` 是起点格的区块内坐标。
/// 四角光照与遮蔽不一致的面（只有单格面会这样）改发一个整块四边形，不切分。
pub(crate) fn emit_frame(
    mesh: &mut MeshData,
    local: [i32; 3],
    face: Face,
    info: &FaceInfo,
    w: i32,
    h: i32,
) {
    if !info.uniform() {
        crate::face::emit_quad(mesh, local, face, info, w, h);
        return;
    }
    let (n, u, v) = face.axes();
    let fi = Face::ALL.iter().position(|&f| f == face).unwrap() as u8;
    let (wf, hf) = (w as f32, h as f32);
    let cut = |len: f32| [0.0, EDGE, len - EDGE, len];
    let tex = [0.0, EDGE, 1.0 - EDGE, 1.0];
    let base = mesh.vertices.len() as u32;
    for (pv, tv) in cut(hf).into_iter().zip(tex) {
        for (pu, tu) in cut(wf).into_iter().zip(tex) {
            let mut p = [0f32; 3];
            for a in 0..3 {
                let along_n = if n[a] > 0 { 1 } else { 0 } * n[a].abs();
                p[a] = (local[a] + along_n) as f32 + u[a] as f32 * pu + v[a] as f32 * pv;
            }
            mesh.vertices.push(Vertex {
                pos: p,
                uv: [tu, tv],
                face: fi,
                texture: info.texture,
                ao: info.ao[0],
                sky_light: info.sky[0],
                block_light: info.block[0],
                tint: info.tint[0],
                flags: info.flags,
            });
        }
    }
    for j in 0..3u32 {
        for i in 0..3u32 {
            let a = base + j * 4 + i;
            mesh.indices.extend([a, a + 1, a + 5, a, a + 5, a + 4]);
        }
    }
}
