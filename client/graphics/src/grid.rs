//! 显卡上的体素网格：相机周围方块的材质和占用，供着色器做射线步进。
//!
//! 默认不创建，谁要用谁建，建了才占显存。布局与更新方式见
//! `docs/design/foundation/voxel-grid.md`。
use crate::lights::LightList;
use wgpu::*;

/// 每个方向能放下的区块数（x、y、z）。
pub const SPAN: [i32; 3] = [16, 8, 16];
/// 区块槽位总数。
pub const SLOTS: u64 = (SPAN[0] * SPAN[1] * SPAN[2]) as u64;
/// 一个区块的格数。
pub const CELLS: usize = 16 * 16 * 16;

const CELL_BYTES: u64 = (CELLS * 4) as u64;
const SLOT_BYTES: u64 = 32;
/// 材质表的项数。0 号留给空气。
pub const MATERIALS: usize = 1 << 16;

/// 一种材质在网格里要用到的属性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Material {
    /// 反射颜色（显示编码）。
    pub albedo: [u8; 3],
    /// 发光强度，0 到 15。
    pub emission: u8,
}

impl Material {
    /// 显卡上的一项：第一个字是颜色和发光，第二个字保留给形状与类别。
    fn packed(self) -> [u32; 2] {
        let [r, g, b] = self.albedo;
        [u32::from_le_bytes([r, g, b, self.emission.min(15)]), 0]
    }
}

/// 一格的编码：0–15 位材质编号（0 是空气），16–19 位天光，20–23 位方块光，其余保留。
pub fn cell(material: u16, sky: u8, block: u8) -> u32 {
    u32::from(material) | u32::from(sky.min(15)) << 16 | u32::from(block.min(15)) << 20
}

/// 这一格有没有东西。只看材质编号，光照位不算。
pub fn occupied(cell: u32) -> bool {
    cell & 0xffff != 0
}

/// 区块里的占用格数，和每个 4×4×4 小块有没有东西（下标 `x + z*4 + y*16`）。
pub fn summary(cells: &[u32; CELLS]) -> (i32, u64) {
    let mut filled = 0;
    let mut mask = 0u64;
    for (i, _) in cells.iter().enumerate().filter(|(_, &c)| occupied(c)) {
        let (x, z, y) = (i % 16, i / 16 % 16, i / 256);
        filled += 1;
        mask |= 1 << (x / 4 + z / 4 * 4 + y / 4 * 16);
    }
    (filled, mask)
}

/// 区块坐标落在哪个槽位。相距整数个 [`SPAN`] 的区块共用槽位。
pub fn slot(chunk: [i32; 3]) -> u32 {
    let [x, y, z] = [0, 1, 2].map(|i| chunk[i].rem_euclid(SPAN[i]));
    (x + z * SPAN[0] + y * SPAN[0] * SPAN[2]) as u32
}

/// 网格的三个缓冲和每个槽位当前装的是谁。
pub struct VoxelGrid {
    cells: Buffer,
    slots: Buffer,
    materials: Buffer,
    held: Vec<Option<[i32; 3]>>,
    /// 材质表在内存里的一份，找发光格用。
    table: Vec<Material>,
    lights: LightList,
}

impl VoxelGrid {
    /// 分配空网格。
    pub fn new(device: &Device) -> Self {
        let buffer = |label, size| {
            // 新缓冲是全零：所有槽位的占用格数为 0，整个网格是空的。
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            cells: buffer("voxel grid cells", SLOTS * CELL_BYTES),
            slots: buffer("voxel grid slots", SLOTS * SLOT_BYTES),
            materials: buffer("voxel grid materials", MATERIALS as u64 * 8),
            held: vec![None; SLOTS as usize],
            table: Vec::new(),
            lights: LightList::default(),
        }
    }

    /// `array<u32>`，每槽位 4096 格，格内下标 `x + z*16 + y*256`。
    pub fn cells(&self) -> &Buffer {
        &self.cells
    }

    /// 每槽位一项：`vec4<i32>`（区块坐标和占用格数）加 `vec4<u32>`（前两个是小块掩码）。
    pub fn slots(&self) -> &Buffer {
        &self.slots
    }

    /// `array<vec2<u32>>`，按材质编号排列。
    pub fn materials(&self) -> &Buffer {
        &self.materials
    }

    /// 网格里现有的灯。
    pub fn lights(&self) -> &LightList {
        &self.lights
    }

    /// 换掉整张材质表：第 `i` 项对应编号 `i`。超出 [`MATERIALS`] 的部分不要。
    pub fn set_materials(&mut self, queue: &Queue, materials: &[Material]) {
        let packed: Vec<_> = materials
            .iter()
            .take(MATERIALS)
            .map(|m| m.packed())
            .collect();
        queue.write_buffer(&self.materials, 0, bytemuck::cast_slice(&packed));
        self.table = materials.to_vec();
    }

    /// 写入一个区块，顶掉槽位里原来的。
    pub fn set(&mut self, queue: &Queue, chunk: [i32; 3], cells: &[u32; CELLS]) {
        let at = slot(chunk);
        let (filled, mask) = summary(cells);
        if filled > 0 {
            let offset = u64::from(at) * CELL_BYTES;
            queue.write_buffer(&self.cells, offset, bytemuck::cast_slice(cells));
        }
        self.record(queue, at, chunk, filled, mask);
        if let Some(old) = self.held[at as usize].replace(chunk) {
            self.lights.remove(old);
        }
        self.lights.set(chunk, cells, &self.table);
    }

    /// 区块卸载。槽位已被别的区块顶掉时什么也不做。
    pub fn remove(&mut self, queue: &Queue, chunk: [i32; 3]) {
        let at = slot(chunk);
        if self.held[at as usize] == Some(chunk) {
            self.record(queue, at, chunk, 0, 0);
            self.held[at as usize] = None;
            self.lights.remove(chunk);
        }
    }

    fn record(&self, queue: &Queue, at: u32, [x, y, z]: [i32; 3], filled: i32, mask: u64) {
        let offset = u64::from(at) * SLOT_BYTES;
        let record = [x, y, z, filled, mask as i32, (mask >> 32) as i32, 0, 0];
        queue.write_buffer(&self.slots, offset, bytemuck::cast_slice(&record));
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
    fn light_bits_do_not_make_air_solid() {
        assert_eq!(cell(7, 15, 20), 7 | 15 << 16 | 15 << 20);
        assert!(!occupied(cell(0, 15, 15)));
        assert!(occupied(cell(1, 0, 0)));
    }

    #[test]
    fn the_mask_marks_the_block_a_cell_sits_in() {
        let mut cells = Box::new([0; CELLS]);
        cells[5 + 9 * 16 + 14 * 256] = cell(1, 0, 0);
        assert_eq!(summary(&cells), (1, 1 << (1 + 2 * 4 + 3 * 16)));
    }
}
