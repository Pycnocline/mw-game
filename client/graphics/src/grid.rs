//! 显卡上的体素网格：相机周围方块的材质和占用，供着色器做射线步进。
//!
//! 默认不创建，谁要用谁建，建了才占显存。布局与更新方式见
//! `docs/design/foundation/voxel-grid.md`。
use crate::lights::LightList;
use wgpu::*;

mod access;
mod part;
mod shape;
mod tracing;

pub use access::GridWriter;
pub use part::{LampLook, LampPart, LAMP_PARTS};
pub use shape::{ShapeBox, SHAPE_BOXES};
pub use tracing::Tracing;

/// 每个方向能放下的区块数（x、y、z）。
pub const SPAN: [i32; 3] = [16, 8, 16];
/// 区块槽位总数。
pub const SLOTS: u64 = (SPAN[0] * SPAN[1] * SPAN[2]) as u64;
/// 一个区块的格数。
pub const CELLS: usize = 16 * 16 * 16;

const CELL_BYTES: u64 = (CELLS * 4) as u64;
const SLOT_BYTES: u64 = 32;
const MATERIAL_BYTES: u64 = 16;
/// 倒影射线的方向每这么多帧重来一遍。
const TURNS: u32 = 64;
/// 材质表的项数。0 号留给空气。
pub const MATERIALS: usize = 1 << 16;

/// 一种材质在网格里要用到的属性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Material {
    /// 反射颜色（显示编码）。
    pub albedo: [u8; 3],
    /// 发光强度，0 到 15。
    pub emission: u8,
    /// 六个面的贴图，顺序是 +X、−X、+Y、−Y、+Z、−Z。
    pub tiles: [u16; 6],
    /// 标了 [`LAMP_ONLY`] 的灯在倒影里的样子。填了就不存贴图。
    pub lamp: Option<LampLook>,
    /// 标了 [`SHAPED`] 的方块用哪一份形状，是 [`VoxelGrid::set_materials`] 里 `shapes` 的下标。填了就不存贴图。
    pub shape: Option<u16>,
}

impl Material {
    /// 显卡上的一项：第一个字是颜色和发光，后三个字每个放一对面的贴图，正面在低位；
    /// 不是整格的灯改放 [`LampLook`]。
    fn packed(self) -> [u32; 4] {
        let [r, g, b] = self.albedo;
        let pair = |i: usize| u32::from(self.tiles[i]) | u32::from(self.tiles[i + 1]) << 16;
        let first = u32::from_le_bytes([r, g, b, self.emission.min(15)]);
        if let Some(lamp) = self.lamp {
            let [a, b, c] = lamp.packed();
            return [first, a, b, c];
        }
        [first, pair(0), pair(2), pair(4)]
    }
}

/// 一格的编码：0–15 位材质编号（0 是空气），16–19 位天光，20–23 位方块光，
/// 24 位 [`LEAFY`]，25 位 [`LAMP_ONLY`]，两位都有是 [`SHAPED`]，26–31 位是它连着哪几个方向；
/// 材质编号为 0 时 26、27 位是 [`WATER`] 和 [`SPRIG`]。
pub fn cell(material: u16, sky: u8, block: u8) -> u32 {
    u32::from(material) | u32::from(sky.min(15)) << 16 | u32::from(block.min(15)) << 20
}

/// 贴图有洞的整格方块（树叶）：倒影按贴图穿过去，间接光当空气。
pub const LEAFY: u32 = 1 << 24;
/// 不是整格的发光方块（火把）：倒影里只画 [`Material::lamp`] 那几个盒子，标了就要填。
pub const LAMP_ONLY: u32 = 1 << 25;

/// 盒子拼成的方块（台阶、栅栏、管道）：只有 [`Material::shape`] 那几个盒子挡射线，标了就要填。
pub const SHAPED: u32 = LEAFY | LAMP_ONLY;

/// 这一格是水。材质编号仍是 0，射线照样穿过去，只有水面要知道光在水里走了多远。
/// 和 [`links`] 共用高位，那边的格子材质编号不为 0。
pub const WATER: u32 = 1 << 26;
/// 这一格是花草。长在水里的占着一整格，不能当成水到这里为止。
pub const SPRIG: u32 = 1 << 27;

/// [`SHAPED`] 的格子连着哪几个方向，第 `i` 位是第 `i` 个面。
pub fn links(mask: u8) -> u32 {
    u32::from(mask & 63) << 26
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
    serial: u64,
    /// 倒影步进的参数，着色器读。
    tracing: Buffer,
    /// 倒影射线轮到第几组方向，从 1 数到 [`TURNS`]。
    turn: u32,
}

impl VoxelGrid {
    /// 分配空网格。
    pub fn new(device: &Device) -> Self {
        Self::numbered(device, 0)
    }

    fn numbered(device: &Device, serial: u64) -> Self {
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
            materials: buffer("voxel grid materials", MATERIALS as u64 * MATERIAL_BYTES),
            held: vec![None; SLOTS as usize],
            table: Vec::new(),
            lights: LightList::default(),
            turn: 0,
            serial,
            tracing: device.create_buffer(&BufferDescriptor {
                label: Some("reflection tracing"),
                size: Tracing::BYTES,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// `array<u32>`，每槽位 4096 格，格内下标 `x + z*16 + y*256`。
    pub fn cells(&self) -> &Buffer {
        &self.cells
    }

    /// 每槽位一项：`vec4<i32>`（区块坐标和占用格数）加 `vec4<u32>`（前两个是小块掩码，
    /// 第三个为 1 表示内容还没写进来）。
    pub fn slots(&self) -> &Buffer {
        &self.slots
    }

    /// `array<vec4<u32>>`，按材质编号排列：颜色和发光，然后是三对面的贴图。
    pub fn materials(&self) -> &Buffer {
        &self.materials
    }

    /// 倒影步进的参数，布局见 [`Tracing::packed`]。
    pub(crate) fn tracing(&self) -> &Buffer {
        &self.tracing
    }

    /// 每画一帧调用一次。`history` 为真时后面有时域累积，射线逐帧换方向。
    pub(crate) fn write_tracing(&mut self, queue: &Queue, tracing: Tracing, history: bool) {
        self.turn = self.turn % TURNS + 1;
        let packed = tracing.packed(history.then_some(self.turn));
        queue.write_buffer(&self.tracing, 0, bytemuck::cast_slice(&packed));
    }

    /// 网格里现有的灯。
    pub fn lights(&self) -> &LightList {
        &self.lights
    }

    /// 换掉整张材质表：第 `i` 项对应编号 `i`。超出 [`MATERIALS`] 的部分不要，盒子也算在里面。
    pub fn set_materials(
        &mut self,
        queue: &Queue,
        materials: Vec<Material>,
        shapes: &[Vec<ShapeBox>],
    ) {
        let packed = shape::table(&materials, shapes);
        queue.write_buffer(&self.materials, 0, bytemuck::cast_slice(&packed));
        self.table = materials;
    }

    /// 写入一个区块，顶掉槽位里原来的。
    pub fn set(&mut self, queue: &Queue, chunk: [i32; 3], cells: &[u32; CELLS]) {
        let at = slot(chunk);
        let (filled, mask) = summary(cells);
        // 全是空气也要写：旁边区块的面要读这里的光照。
        let offset = u64::from(at) * CELL_BYTES;
        queue.write_buffer(&self.cells, offset, bytemuck::cast_slice(cells));
        self.record(queue, at, chunk, filled, mask, false);
        if let Some(old) = self.held[at as usize].replace(chunk) {
            self.lights.remove(old);
        }
        self.lights.set(chunk, cells, &self.table);
    }

    /// 区块已经加载，内容还没轮到写。射线穿过它时不能说看见了天空。
    /// 已经写过内容的区块保持原样，等新内容来换。
    pub fn expect(&mut self, queue: &Queue, chunk: [i32; 3]) {
        let at = slot(chunk);
        if self.held[at as usize] == Some(chunk) {
            return;
        }
        self.record(queue, at, chunk, 0, 0, true);
        if let Some(old) = self.held[at as usize].replace(chunk) {
            self.lights.remove(old);
        }
    }

    /// 区块卸载。槽位已被别的区块顶掉时什么也不做。
    pub fn remove(&mut self, queue: &Queue, chunk: [i32; 3]) {
        let at = slot(chunk);
        if self.held[at as usize] == Some(chunk) {
            // 记一个到不了的坐标，着色器才知道这里没有数据。
            self.record(queue, at, [i32::MAX; 3], 0, 0, false);
            self.held[at as usize] = None;
            self.lights.remove(chunk);
        }
    }

    fn record(
        &self,
        queue: &Queue,
        at: u32,
        [x, y, z]: [i32; 3],
        filled: i32,
        mask: u64,
        waiting: bool,
    ) {
        let offset = u64::from(at) * SLOT_BYTES;
        let (low, high) = (mask as i32, (mask >> 32) as i32);
        let record = [x, y, z, filled, low, high, i32::from(waiting), 0];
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
