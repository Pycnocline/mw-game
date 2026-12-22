//! 显卡上的体素网格：相机周围方块的占用、颜色和发光，供着色器做射线步进。
//!
//! 默认不创建，谁要用谁建，建了才占显存。布局与更新方式见
//! `docs/design/foundation/voxel-grid.md`。
use wgpu::*;

/// 每个方向能放下的区块数（x、y、z）。
pub const SPAN: [i32; 3] = [16, 8, 16];
/// 区块槽位总数。
pub const SLOTS: u64 = (SPAN[0] * SPAN[1] * SPAN[2]) as u64;
/// 一个区块的格数。
pub const CELLS: usize = 16 * 16 * 16;

const CELL_BYTES: u64 = (CELLS * 4) as u64;
const TAG_BYTES: u64 = 16;

/// 占用位。是不是空气只看它：其余的位可能另存别的信息。
pub const SOLID: u32 = 1 << 15;

/// 一格的编码。0 是空气。
pub fn cell(albedo: [u8; 3], emission: u8) -> u32 {
    let [r, g, b] = albedo.map(|v| u32::from(v >> 3));
    r | g << 5 | b << 10 | SOLID | u32::from(emission.min(15)) << 16
}

/// 区块坐标落在哪个槽位。相距整数个 [`SPAN`] 的区块共用槽位。
pub fn slot(chunk: [i32; 3]) -> u32 {
    let [x, y, z] = [0, 1, 2].map(|i| chunk[i].rem_euclid(SPAN[i]));
    (x + z * SPAN[0] + y * SPAN[0] * SPAN[2]) as u32
}

/// 网格的两个缓冲和每个槽位当前装的是谁。
pub struct VoxelGrid {
    cells: Buffer,
    tags: Buffer,
    held: Vec<Option<[i32; 3]>>,
}

impl VoxelGrid {
    /// 分配空网格。
    pub fn new(device: &Device) -> Self {
        let buffer = |label, size| {
            // 新缓冲是全零：所有标签的非空格数为 0，整个网格是空的。
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            cells: buffer("voxel grid cells", SLOTS * CELL_BYTES),
            tags: buffer("voxel grid tags", SLOTS * TAG_BYTES),
            held: vec![None; SLOTS as usize],
        }
    }

    /// `array<u32>`，每槽位 4096 格，格内下标 `x + z*16 + y*256`。
    pub fn cells(&self) -> &Buffer {
        &self.cells
    }

    /// `array<vec4<i32>>`，每槽位一项：区块坐标和非空格数。
    pub fn tags(&self) -> &Buffer {
        &self.tags
    }

    /// 写入一个区块，顶掉槽位里原来的。
    pub fn set(&mut self, queue: &Queue, chunk: [i32; 3], cells: &[u32; CELLS]) {
        let at = slot(chunk);
        let filled = cells.iter().filter(|&&c| c & SOLID != 0).count() as i32;
        if filled > 0 {
            let offset = u64::from(at) * CELL_BYTES;
            queue.write_buffer(&self.cells, offset, bytemuck::cast_slice(cells));
        }
        self.tag(queue, at, chunk, filled);
        self.held[at as usize] = Some(chunk);
    }

    /// 区块卸载。槽位已被别的区块顶掉时什么也不做。
    pub fn remove(&mut self, queue: &Queue, chunk: [i32; 3]) {
        let at = slot(chunk);
        if self.held[at as usize] == Some(chunk) {
            self.tag(queue, at, chunk, 0);
            self.held[at as usize] = None;
        }
    }

    fn tag(&self, queue: &Queue, at: u32, [x, y, z]: [i32; 3], filled: i32) {
        let offset = u64::from(at) * TAG_BYTES;
        queue.write_buffer(&self.tags, offset, bytemuck::cast_slice(&[x, y, z, filled]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_wrap_and_never_collide_inside_one_span() {
        let mut seen = std::collections::HashSet::new();
        for x in -8..8 {
            for y in -4..4 {
                for z in -8..8 {
                    assert!(seen.insert(slot([x, y, z])));
                }
            }
        }
        assert_eq!(seen.len() as u64, SLOTS);
        assert_eq!(slot([-1, -1, -1]), slot([15, 7, 15]));
    }

    #[test]
    fn solid_cells_are_never_zero() {
        assert_eq!(cell([0, 0, 0], 0), 1 << 15);
        assert_eq!(cell([255, 0, 8], 20), 31 | 1 << 10 | 1 << 15 | 15 << 16);
    }
}
