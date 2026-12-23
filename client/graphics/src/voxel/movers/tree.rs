//! 包围盒树：按最长的方向对半分到每片叶子几个面，再按先序排成一列。
//! 每个节点记着“没碰到时跳到哪个节点”，着色器不用栈，一个循环走完。
use super::quad::Quad;
use super::MOST;
use glam::Vec3;

/// 一片叶子最多几个面。
const LEAF: usize = 4;
/// 对半分时每半至少两个面，所以叶子不会多于面数的一半，节点总数不会多于面数。
const MOST_NODES: usize = MOST;

pub(super) type Word = [u32; 4];
/// 缓冲要放得下多少项：一项表头，每个节点两项，每个面三项。
pub(super) const MOST_WORDS: usize = 1 + 2 * MOST_NODES + 3 * MOST;

struct Node {
    bounds: [Vec3; 2],
    /// 碰不到这个盒子时接着看哪个节点；等于节点总数时走完了。
    skip: u32,
    /// 叶子的第一个面和面数，不是叶子时面数为 0。
    first: u32,
    count: u32,
}

fn around(quads: &[Quad]) -> [Vec3; 2] {
    quads
        .iter()
        .map(Quad::bounds)
        .fold([Vec3::MAX, Vec3::MIN], |[a, b], [lo, hi]| {
            [a.min(lo), b.max(hi)]
        })
}

fn grow(nodes: &mut Vec<Node>, quads: &mut [Quad], first: usize) {
    let me = nodes.len();
    let bounds = around(quads);
    let leaf = quads.len() <= LEAF;
    nodes.push(Node {
        bounds,
        skip: 0,
        first: first as u32,
        count: if leaf { quads.len() as u32 } else { 0 },
    });
    if !leaf {
        let size = bounds[1] - bounds[0];
        let axis = (0..3).fold(0, |a, b| if size[b] > size[a] { b } else { a });
        let half = quads.len() / 2;
        quads.select_nth_unstable_by(half, |a, b| a.middle()[axis].total_cmp(&b.middle()[axis]));
        let (left, right) = quads.split_at_mut(half);
        grow(nodes, left, first);
        grow(nodes, right, first + half);
    }
    nodes[me].skip = nodes.len() as u32;
}

/// 排好树，返回整份缓冲的内容。`quads` 的次序会变，不能为空。
pub(super) fn pack(quads: &mut [Quad]) -> Vec<Word> {
    let mut nodes = Vec::with_capacity(quads.len());
    grow(&mut nodes, quads, 0);
    let start = 1 + 2 * nodes.len();
    let mut words = Vec::with_capacity(start + 3 * quads.len());
    words.push([nodes.len() as u32, start as u32, 0, 0]);
    for n in &nodes {
        let [lo, hi] = n.bounds.map(|v| v.to_array().map(f32::to_bits));
        words.push([lo[0], lo[1], lo[2], n.skip]);
        words.push([hi[0], hi[1], hi[2], n.first | n.count << 24]);
    }
    words.extend(quads.iter().flat_map(Quad::packed));
    words
}
