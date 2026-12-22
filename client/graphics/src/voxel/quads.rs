//! 区块网格按四边形存放：每个四边形四个连续的顶点，全部区块共用一份 16 位索引。
//!
//! 网格的索引几乎都是“四个点、两个三角形”的重复，不必每个区块各存一份。上传时按
//! 四边形重排顶点，绘制时用 `base_vertex` 指到要画的那一段，索引总从零开始。
use super::batch::DrawIndexedIndirectArgs;
use mw_scene::voxel::MeshPart;
use std::ops::Range;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

/// 一个四边形的顶点数。
pub(super) const CORNERS: u32 = 4;
/// 一条命令最多画多少个四边形，更多的拆成几条。比 16 位能编出的少一个：
/// 有的图形接口总把 0xFFFF 当作图元重启标记，不能拿它当顶点号。
pub(super) const MAX_QUADS: u32 = u16::MAX as u32 / CORNERS;

/// 四边形画哪几面。两种画法在共用索引里各占一段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sides {
    /// 四边形 `abcd` 画成 `abc` 和 `acd`。
    Front,
    /// 花草的面片：正反两面用同样四个顶点。
    Both,
}

impl Sides {
    const BOTH: [u16; 12] = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];

    /// 一个四边形的索引。
    fn pattern(self) -> &'static [u16] {
        match self {
            Self::Front => &Self::BOTH[..6],
            Self::Both => &Self::BOTH,
        }
    }

    /// 这种画法在共用索引里的起点。
    fn first_index(self) -> u32 {
        match self {
            Self::Front => 0,
            Self::Both => MAX_QUADS * Self::Front.pattern().len() as u32,
        }
    }
}

/// 共用索引的内容：先是只画正面的一段，再是画两面的一段。
fn index_data() -> Vec<u16> {
    let run = |sides: Sides| {
        (0..MAX_QUADS as u16)
            .flat_map(move |q| sides.pattern().iter().map(move |i| q * CORNERS as u16 + i))
    };
    run(Sides::Front).chain(run(Sides::Both)).collect()
}

pub(super) fn index_buffer(device: &Device) -> Buffer {
    device.create_buffer_init(&BufferInitDescriptor {
        label: Some("chunk quad indices"),
        contents: bytemuck::cast_slice(&index_data()),
        usage: BufferUsages::INDEX,
    })
}

/// 按原来的先后给出网格的四边形，内容是顶点号。两个三角形各自的首个顶点不变，
/// 所以对角线和按首个顶点取值的属性都与原来相同。倒着写的反面会先画后一个三角形；
/// 只有不剔背面的半透明十字面片，共用边上的个别采样点可能因此略有不同。
///
/// 配不成对的三角形把最后一点重复一次，多出来的三角形没有面积。`part` 须是有效网格。
pub(super) fn quads(part: &MeshPart) -> impl Iterator<Item = [u32; 4]> + '_ {
    let mut rest = part.indices.as_slice();
    std::iter::from_fn(move || {
        let (&[a, b, c], after) = rest.split_first_chunk()?;
        rest = after;
        if let Some((&[p, q, r], after)) = rest.split_first_chunk() {
            let quad = match p == a {
                true if q == c => Some([a, b, c, r]),
                // 反面常把两个三角形倒着写。
                true if r == b => Some([a, q, b, c]),
                _ => None,
            };
            if let Some(quad) = quad {
                rest = after;
                return Some(quad);
            }
        }
        Some([a, b, c, c])
    })
}

/// `back` 是不是 `front` 的反面，并且能和它用同样四个顶点画出来。
pub(super) fn is_back_of(back: [u32; 4], front: [u32; 4]) -> bool {
    let [a, b, c, d] = front;
    back == [a, d, c, b] && c != d
}

/// 画第 `quads` 段四边形的命令；`base_vertex` 是网格第一个顶点的位置。
pub(super) fn commands(
    base_vertex: u32,
    quads: Range<u32>,
    sides: Sides,
    slot: u32,
) -> impl Iterator<Item = DrawIndexedIndirectArgs> {
    let end = quads.end;
    quads.step_by(MAX_QUADS as usize).map(move |first| {
        let count = (end - first).min(MAX_QUADS);
        DrawIndexedIndirectArgs {
            index_count: count * sides.pattern().len() as u32,
            instance_count: 1,
            first_index: sides.first_index(),
            base_vertex: (base_vertex + first * CORNERS) as i32,
            first_instance: slot,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(indices: &[u32]) -> Vec<[u32; 4]> {
        let part = MeshPart {
            vertices: Vec::new(),
            indices: indices.to_vec(),
        };
        quads(&part).collect()
    }

    #[test]
    fn both_diagonals_back_faces_and_shared_corners_pair_up() {
        assert_eq!(split(&[0, 1, 2, 0, 2, 3]), [[0, 1, 2, 3]]);
        assert_eq!(split(&[1, 2, 3, 1, 3, 0]), [[1, 2, 3, 0]]);
        // 花草的正反两面。
        assert_eq!(
            split(&[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2]),
            [[0, 1, 2, 3], [0, 3, 2, 1]]
        );
        // 与相邻四边形共用顶点。
        assert_eq!(
            split(&[0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5]),
            [[0, 1, 5, 4], [1, 2, 6, 5]]
        );
    }

    #[test]
    fn only_a_true_back_face_shares_corners() {
        assert!(is_back_of([0, 3, 2, 1], [0, 1, 2, 3]));
        assert!(!is_back_of([4, 7, 6, 5], [0, 1, 2, 3]));
        assert!(!is_back_of([0, 1, 2, 3], [0, 1, 2, 3]));
        // 单个三角形补成的四边形不算。
        assert!(!is_back_of([0, 2, 2, 1], [0, 1, 2, 2]));
    }

    #[test]
    fn unpaired_triangles_are_padded_without_losing_any() {
        assert_eq!(
            split(&[0, 1, 2, 3, 4, 5, 3, 5, 6, 7, 8, 9]),
            [[0, 1, 2, 2], [3, 4, 5, 6], [7, 8, 9, 9]]
        );
        assert!(split(&[]).is_empty());
    }

    #[test]
    fn shared_indices_stay_clear_of_the_restart_marker() {
        let data = index_data();
        assert_eq!(data[..12], [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        let both = Sides::Both.first_index() as usize;
        assert_eq!(data[both - 3..both], [65_528, 65_530, 65_531]);
        assert_eq!(data[both..both + 12], Sides::BOTH);
        assert_eq!(data[both + 12], 4);
        assert_eq!(data.len(), (MAX_QUADS * (6 + 12)) as usize);
        assert_eq!(data.iter().max(), Some(&(MAX_QUADS as u16 * 4 - 1)));
        assert!(!data.contains(&u16::MAX));
    }

    #[test]
    fn long_ranges_split_into_commands_that_cover_every_quad_once() {
        let ranges = [(0, 1), (7, MAX_QUADS), (3, MAX_QUADS + 1), (0, 50_000)];
        let sides = [(Sides::Front, 6), (Sides::Both, 12)];
        for ((first, count), (sides, each)) in
            ranges.into_iter().flat_map(|r| sides.map(|s| (r, s)))
        {
            let mut next = 100 + first * CORNERS;
            for c in commands(100, first..first + count, sides, 9) {
                assert_eq!(
                    (c.first_index, c.first_instance, c.instance_count),
                    (sides.first_index(), 9, 1)
                );
                assert!(c.index_count > 0 && c.index_count <= MAX_QUADS * each);
                assert_eq!(c.base_vertex as u32, next);
                next += c.index_count / each * CORNERS;
            }
            assert_eq!(next, 100 + (first + count) * CORNERS);
        }
        assert_eq!(commands(0, 5..5, Sides::Front, 0).count(), 0);
    }
}
