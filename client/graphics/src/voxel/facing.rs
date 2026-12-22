//! 区块网格按面朝向分组，只提交可能朝着观察者的那几组。
//!
//! 上传时把三角形排成七组：六个朝向，最后是不能按朝向取舍的（斜面、叶簇、液面）。
//! 背对观察者的面本来就会被显卡剔掉，但那时顶点已经算过；整组不提交就省下了这部分，
//! 画面不变。
use glam::Vec3;
use mw_scene::voxel::vertex::flags;
use mw_scene::voxel::MeshPart;

/// 能按朝向取舍的组数，编号同 `vertex::NORMALS`。之后还有一组始终要画。
const SIDES: usize = 6;
const GROUPS: usize = SIDES + 1;
/// 两段之间隔着的背面不超过这么多个索引时并成一条命令：多算几个顶点比多一条命令便宜。
const BRIDGE: u32 = 192;
/// 摆动的叶面会偏离原平面；偏移随位置变化，面会略微倾斜，所以离得越远余量越大。
/// 要盖住 `shaders/surface.wgsl` 和 `voxel.wgsl` 顶点着色里的摆动（幅度 0.04，
/// 相邻一格的偏移最多差约 0.054）。那边改幅度或频率时，这里要跟着改。
const SWAY_OFFSET: f32 = 0.1;
const SWAY_SLOPE: f32 = 0.07;

/// 从哪里看。
#[derive(Clone, Copy, Debug)]
pub(super) enum Facing {
    /// 透视相机的位置。
    Eye(Vec3),
    /// 平行光，指向光源。
    Light(Vec3),
}

/// 一个区块网格的分组。
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct FaceGroups {
    /// 各组在索引里的终点。
    ends: [u32; GROUPS],
    /// 各朝向最靠后的平面，相对区块原点：相机不越过它，整组都是背面。
    planes: [f32; SIDES],
    /// 按位记哪些组含有会摆动的面。
    sway: u8,
}

/// 三角形的朝向。斜面和没有面积的返回 `None`。
fn side(corners: [Vec3; 3]) -> Option<usize> {
    let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let axis = match n.to_array().map(|v| v != 0.) {
        [true, false, false] => 0,
        [false, true, false] => 1,
        [false, false, true] => 2,
        _ => return None,
    };
    Some(axis * 2 + usize::from(n[axis] < 0.))
}

/// 把 `part` 的三角形按组排好，组内保持原来的先后。`part` 须是有效网格。
pub(super) fn arrange(part: &MeshPart) -> (Vec<u32>, FaceGroups) {
    let mut out = FaceGroups::default();
    for (g, plane) in out.planes.iter_mut().enumerate() {
        *plane = [f32::INFINITY, f32::NEG_INFINITY][g % 2];
    }
    let mut heads = [0u32; GROUPS];
    let groups: Vec<u8> = part
        .indices
        .chunks_exact(3)
        .map(|t| {
            let v = [t[0], t[1], t[2]].map(|i| &part.vertices[i as usize]);
            let marks = v.iter().fold(0, |all, v| all | v.flags);
            // 液面会起伏，叶簇在阴影里要移走，都不按朝向取舍。
            let loose = marks & flags::LIQUID != 0 || flags::is_card(marks);
            let corners = v.map(|v| Vec3::from(v.pos));
            let group = side(corners).filter(|_| !loose).unwrap_or(SIDES);
            if let Some(plane) = out.planes.get_mut(group) {
                let at = corners[0][group / 2];
                *plane = if group.is_multiple_of(2) {
                    plane.min(at)
                } else {
                    plane.max(at)
                };
                out.sway |= u8::from(marks & flags::SWAY != 0) << group;
            }
            heads[group] += 3;
            group as u8
        })
        .collect();
    let mut end = 0;
    for (head, stop) in heads.iter_mut().zip(&mut out.ends) {
        let count = std::mem::replace(head, end);
        end += count;
        *stop = end;
    }
    let mut indices = vec![0; end as usize];
    for (t, g) in part.indices.chunks_exact(3).zip(groups) {
        let head = &mut heads[usize::from(g)];
        indices[*head as usize..*head as usize + 3].copy_from_slice(t);
        *head += 3;
    }
    (indices, out)
}

impl FaceGroups {
    /// 第 `side` 组里是否可能有朝着观察者的面。拿不准时一律算有。
    fn faces(&self, side: usize, origin: Vec3, facing: Facing) -> bool {
        let axis = side / 2;
        let sign = if side.is_multiple_of(2) { 1. } else { -1. };
        match facing {
            Facing::Light(dir) => dir[axis] * sign > -1e-4,
            Facing::Eye(eye) => {
                let local = eye - origin;
                // 世界坐标很大时单精度有舍入，留一点余量。
                let mut slack = 0.01 + eye.abs().max_element() * 1e-6;
                if self.sway & 1 << side != 0 {
                    let far = local.distance(Vec3::splat(8.)) + 16.;
                    slack += SWAY_OFFSET + SWAY_SLOPE * far;
                }
                (local[axis] - self.planes[side]) * sign > -slack
            }
        }
    }

    /// 依次给出要提交的索引段：相对网格第一个索引的起点和个数。
    pub fn spans(&self, origin: Vec3, facing: Facing, mut emit: impl FnMut(u32, u32)) {
        let mut open: Option<(u32, u32)> = None;
        let mut start = 0;
        for (g, &end) in self.ends.iter().enumerate() {
            let first = std::mem::replace(&mut start, end);
            if first == end || g < SIDES && !self.faces(g, origin, facing) {
                continue;
            }
            open = match open {
                Some((from, to)) if first - to <= BRIDGE => Some((from, end)),
                _ => {
                    if let Some((from, to)) = open {
                        emit(from, to - from);
                    }
                    Some((first, end))
                }
            };
        }
        if let Some((from, to)) = open {
            emit(from, to - from);
        }
    }

    /// 全部算作始终要画的一组。
    #[cfg(test)]
    pub fn whole(index_count: u32) -> Self {
        let mut ends = [0; GROUPS];
        ends[SIDES] = index_count;
        Self {
            ends,
            ..Self::default()
        }
    }
}
