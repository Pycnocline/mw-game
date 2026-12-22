//! 区块网格按面朝向分组，只提交可能朝着观察者的那几组。
//!
//! 上传时把四边形排成八组：六个朝向，再是不能按朝向取舍的（斜面、叶簇、液面），最后是
//! 正反两面都画的面片。
//! 背对观察者的面本来就会被显卡剔掉，但那时顶点已经算过；整组不提交就省下了这部分，
//! 画面不变。
use super::quads::{is_back_of, quads, Sides};
use glam::Vec3;
use mw_scene::voxel::vertex::flags;
use mw_scene::voxel::MeshPart;
use std::ops::Range;

/// 能按朝向取舍的组数，编号同 `vertex::NORMALS`。之后两组始终要画：单面的和双面的。
const SIDES: usize = 6;
const BOTH: usize = SIDES + 1;
const GROUPS: usize = BOTH + 1;
/// 两段之间隔着的背面不超过这么多个四边形时并成一条命令：多算几个顶点比多一条命令便宜。
const BRIDGE: u32 = 32;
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
    /// 各组的终点，以四边形计。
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

/// 把 `part` 的四边形按组排好，组内保持原来的先后；返回重排后的顶点号，每四个是一个
/// 四边形。`part` 须是有效网格。
pub(super) fn arrange(part: &MeshPart) -> (Vec<u32>, FaceGroups) {
    let mut out = FaceGroups::default();
    for (g, plane) in out.planes.iter_mut().enumerate() {
        *plane = [f32::INFINITY, f32::NEG_INFINITY][g % 2];
    }
    let mut heads = [0u32; GROUPS];
    let mut rest = quads(part).peekable();
    let sorted: Vec<(u8, [u32; 4])> = std::iter::from_fn(|| {
        let quad = rest.next()?;
        let paired = rest.next_if(|&back| is_back_of(back, quad)).is_some();
        Some((quad, paired))
    })
    .map(|(quad, paired)| {
        if paired {
            heads[BOTH] += 1;
            return (BOTH as u8, quad);
        }
        let v = quad.map(|i| &part.vertices[i as usize]);
        let marks = v.iter().fold(0, |all, v| all | v.flags);
        // 液面会起伏，叶簇在阴影里要移走，都不按朝向取舍。
        let loose = marks & flags::LIQUID != 0 || flags::is_card(marks);
        let [a, b, c, d] = v.map(|v| Vec3::from(v.pos));
        let single = quad[2] == quad[3];
        // 折起来的四边形两半朝向不同，也归到始终要画的一组。
        let group = side([a, b, c])
            .filter(|&s| !loose && (single || side([a, c, d]) == Some(s)))
            .unwrap_or(SIDES);
        if let Some(plane) = out.planes.get_mut(group) {
            let at = a[group / 2];
            *plane = if group.is_multiple_of(2) {
                plane.min(at)
            } else {
                plane.max(at)
            };
            out.sway |= u8::from(marks & flags::SWAY != 0) << group;
        }
        heads[group] += 1;
        (group as u8, quad)
    })
    .collect();
    let mut end = 0;
    for (head, stop) in heads.iter_mut().zip(&mut out.ends) {
        let count = std::mem::replace(head, end);
        end += count;
        *stop = end;
    }
    let mut order = vec![[0; 4]; end as usize];
    for (g, quad) in sorted {
        let head = &mut heads[usize::from(g)];
        order[*head as usize] = quad;
        *head += 1;
    }
    (order.into_flattened(), out)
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

    /// 依次给出要提交的四边形段和画法，从网格第一个四边形数起。
    pub fn spans(&self, origin: Vec3, facing: Facing, mut emit: impl FnMut(Range<u32>, Sides)) {
        let mut open: Option<(u32, u32)> = None;
        let mut start = 0;
        for (g, &end) in self.ends[..BOTH].iter().enumerate() {
            let first = std::mem::replace(&mut start, end);
            if first == end || g < SIDES && !self.faces(g, origin, facing) {
                continue;
            }
            open = match open {
                Some((from, to)) if first - to <= BRIDGE => Some((from, end)),
                _ => {
                    if let Some((from, to)) = open {
                        emit(from..to, Sides::Front);
                    }
                    Some((first, end))
                }
            };
        }
        if let Some((from, to)) = open {
            emit(from..to, Sides::Front);
        }
        // 索引的排法不同，不能和前面的并成一条。
        if self.ends[BOTH] > start {
            emit(start..self.ends[BOTH], Sides::Both);
        }
    }

    /// 全部算作始终要画的一组。
    #[cfg(test)]
    pub fn whole(quads: u32) -> Self {
        let mut ends = [0; GROUPS];
        ends[SIDES..].fill(quads);
        Self {
            ends,
            ..Self::default()
        }
    }
}
