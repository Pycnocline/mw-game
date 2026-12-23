//! 动态模型（掉落物与生物）的 3 槽环形缓冲，合并为单次绘制提交，不再走 `PLACEHOLDER`。
use super::gpu_buf::GrowBuffer;
use super::layers::LayerTable;
use mw_scene::voxel::vertex::VERTEX_BYTES;
use mw_scene::voxel::ChunkMesh;
use wgpu::*;

/// 环形缓冲槽位数，覆盖在途帧以避免 CPU/GPU 写入竞争与停顿。
pub const RING_SLOTS: usize = 3;

/// 初始每槽顶点数与索引数容量提示。
const INIT_VERTEX_BYTES: u64 = 4096 * VERTEX_BYTES as u64;
const INIT_INDEX_BYTES: u64 = 6144 * 4;

/// 3 槽环形索引状态，每次 `advance` 在 `0..RING_SLOTS` 间轮转。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RingIndex {
    current: usize,
}

impl RingIndex {
    /// 推进到下一槽位并返回新槽位下标。
    pub fn advance(&mut self) -> usize {
        self.current = (self.current + 1) % RING_SLOTS;
        self.current
    }

    /// 返回当前活动槽位下标。
    pub fn current(&self) -> usize {
        self.current
    }
}

/// 将本帧所有动态网格按世界坐标合并为单个顶点字节流与重基址索引列表。
/// 由于着色器 `origins[0]` 绑定为零向量，此处将 `m.key * 16` 预烘焙进顶点坐标，
/// 从而在不改动 `pack.rs` 契约的前提下把所有掉落物与生物合成为 1 次绘制。
pub fn pack_dynamic_meshes(meshes: &[ChunkMesh], layers: &LayerTable) -> (Vec<u8>, Vec<u32>) {
    let mut vertex_bytes = Vec::new();
    let mut indices = Vec::new();
    let mut base_vertex: u32 = 0;
    for m in meshes {
        let part = &m.opaque;
        if !part.is_valid() || part.is_empty() {
            continue;
        }
        let origin = m.key.map(|v| (v * 16) as f32);
        vertex_bytes.reserve(part.vertices.len() * VERTEX_BYTES);
        for v in &part.vertices {
            let mut shifted = *v;
            shifted.tile = layers.layer(v.tile);
            shifted.pos[0] += origin[0];
            shifted.pos[1] += origin[1];
            shifted.pos[2] += origin[2];
            vertex_bytes.extend_from_slice(&shifted.to_bytes());
        }
        indices.reserve(part.indices.len());
        indices.extend(part.indices.iter().map(|i| i + base_vertex));
        base_vertex += part.vertices.len() as u32;
    }
    (vertex_bytes, indices)
}

struct RingSlot {
    vertices: GrowBuffer,
    indices: GrowBuffer,
}

/// 持有 3 组独立可增长顶点/索引缓冲的动态网格渲染器。
pub(super) struct DynamicRing {
    slots: [RingSlot; RING_SLOTS],
    ring: RingIndex,
    index_count: u32,
    vertex_bytes: usize,
    /// 上一帧画出的槽位、索引数和顶点字节数。
    drawn: Option<(usize, u32, usize)>,
}

impl DynamicRing {
    pub fn new(device: &Device) -> Self {
        let make_slot = || RingSlot {
            vertices: GrowBuffer::new(
                device,
                "dynamic vertices",
                INIT_VERTEX_BYTES,
                BufferUsages::VERTEX | BufferUsages::COPY_DST,
            ),
            indices: GrowBuffer::new(
                device,
                "dynamic indices",
                INIT_INDEX_BYTES,
                BufferUsages::INDEX | BufferUsages::COPY_DST,
            ),
        };
        Self {
            slots: [make_slot(), make_slot(), make_slot()],
            ring: RingIndex::default(),
            index_count: 0,
            vertex_bytes: 0,
            drawn: None,
        }
    }

    /// 切换至下一环形槽位并上传本帧合并后的动态网格；空切片则跳过上传与绘制。
    pub fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        meshes: &[ChunkMesh],
        layers: &LayerTable,
    ) {
        let (vbytes, indices) = pack_dynamic_meshes(meshes, layers);
        if indices.is_empty() {
            self.index_count = 0;
            return;
        }
        let slot_idx = self.ring.advance();
        let slot = &mut self.slots[slot_idx];
        slot.vertices.write_bytes(device, queue, &vbytes);
        slot.indices
            .write_bytes(device, queue, bytemuck::cast_slice(&indices));
        self.index_count = indices.len() as u32;
        self.vertex_bytes = vbytes.len();
    }

    /// 记下这一帧画了什么。
    pub fn finish_frame(&mut self) {
        self.drawn = self
            .has_draw()
            .then(|| (self.ring.current(), self.index_count, self.vertex_bytes));
    }

    /// 本帧顶点绑第 0 路、上一帧绑第 1 路再画一次。模型每帧重新合并，没有编号可对应，
    /// 所以只在两帧的顶点数和索引数都相同时才画；数量变化的那一帧按静止处理。
    pub fn draw_moved(&self, pass: &mut RenderPass<'_>) {
        let same = |(_, indices, bytes): &(usize, u32, usize)| {
            *indices == self.index_count && *bytes == self.vertex_bytes
        };
        let Some((was, ..)) = self.drawn.filter(|d| self.has_draw() && same(d)) else {
            return;
        };
        pass.set_vertex_buffer(1, self.slots[was].vertices.buffer().slice(..));
        self.draw(pass);
    }

    pub fn clear(&mut self) {
        self.index_count = 0;
    }

    pub fn has_draw(&self) -> bool {
        self.index_count > 0
    }

    /// 将所有动态模型作为单次 `draw_indexed` 提交到当前通道。
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        if self.index_count == 0 {
            return;
        }
        let slot = &self.slots[self.ring.current()];
        pass.set_vertex_buffer(0, slot.vertices.buffer().slice(..));
        pass.set_index_buffer(slot.indices.buffer().slice(..), IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::super::layers::dedupe;
    use super::super::textures::TileSet;
    use super::*;
    use mw_scene::voxel::vertex::ChunkVertex;
    use mw_scene::voxel::MeshPart;

    fn sample_mesh(key: [i32; 3], x: f32) -> ChunkMesh {
        let v = |px| ChunkVertex {
            pos: [px, 0.0, 0.0],
            normal: 2,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 0,
            sky_light: 15,
            ao: 0,
            flags: 0,
        };
        ChunkMesh {
            key: key.map(i64::from),
            revision: 1,
            opaque: MeshPart {
                vertices: vec![v(x), v(x + 1.0), v(x + 2.0)],
                indices: vec![0, 1, 2],
            },
            ..Default::default()
        }
    }

    #[test]
    fn ring_index_rotates_through_three_slots() {
        let mut ring = RingIndex::default();
        assert_eq!(ring.current(), 0);
        let seq: Vec<usize> = (0..7).map(|_| ring.advance()).collect();
        assert_eq!(seq, vec![1, 2, 0, 1, 2, 0, 1]);
        assert_eq!(ring.current(), 1);
    }

    #[test]
    fn pack_dynamic_meshes_bakes_origin_and_rebases_indices() {
        let meshes = vec![sample_mesh([1, 0, -2], 0.5), sample_mesh([0, 2, 0], 1.0)];
        let (vbytes, indices) = pack_dynamic_meshes(&meshes, &LayerTable::default());
        assert_eq!(vbytes.len(), 6 * VERTEX_BYTES);
        assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);
        let mut first = [0u8; VERTEX_BYTES];
        first.copy_from_slice(&vbytes[0..VERTEX_BYTES]);
        let v0 = ChunkVertex::from_bytes(&first);
        assert_eq!(v0.pos, [16.5, 0.0, -32.0]);
        let mut fourth = [0u8; VERTEX_BYTES];
        fourth.copy_from_slice(&vbytes[3 * VERTEX_BYTES..4 * VERTEX_BYTES]);
        let v3 = ChunkVertex::from_bytes(&fourth);
        assert_eq!(v3.pos, [1.0, 32.0, 0.0]);
    }

    #[test]
    fn pack_dynamic_meshes_maps_slots_to_layers() {
        // 槽位 1 和 2 图像相同，槽位 2 应当换成第 1 层。
        let set = TileSet {
            size: 1,
            layers: vec![vec![0; 4], vec![5; 4], vec![5; 4]],
            surfaces: vec![],
        };
        let table = dedupe(&set, 16).table;
        let mut mesh = sample_mesh([0, 0, 0], 0.0);
        mesh.opaque.vertices.iter_mut().for_each(|v| v.tile = 2);
        let (vbytes, _) = pack_dynamic_meshes(&[mesh], &table);
        let mut first = [0u8; VERTEX_BYTES];
        first.copy_from_slice(&vbytes[0..VERTEX_BYTES]);
        assert_eq!(ChunkVertex::from_bytes(&first).tile, 1);
    }

    #[test]
    fn empty_dynamic_meshes_produce_empty_output() {
        let (vbytes, indices) = pack_dynamic_meshes(&[], &LayerTable::default());
        assert!(vbytes.is_empty());
        assert!(indices.is_empty());
    }
}
