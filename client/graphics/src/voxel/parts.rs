//! 会动部件的合批绘制：形状常驻显存，每帧只传姿态，同一形状一次画完。
//! 姿态放在第二路逐实例顶点缓冲里，不占绑定组。
use super::dynamic::{RingIndex, RING_SLOTS};
use super::gpu_buf::GrowBuffer;
use super::layers::LayerTable;
use super::VoxelRenderer;
use mw_scene::voxel::parts::{PartFrame, PartRun, PART_BYTES};
use mw_scene::voxel::MeshPart;
use std::ops::Range;
use wgpu::*;

const ROWS: [VertexAttribute; 4] =
    vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Unorm8x4];
const ROWS_WAS: [VertexAttribute; 3] =
    vertex_attr_array![7 => Float32x4, 8 => Float32x4, 9 => Float32x4];

/// 逐实例的姿态，绑在第 1 路。
pub(crate) const INSTANCES: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: PART_BYTES as u64,
    step_mode: VertexStepMode::Instance,
    attributes: &ROWS,
};
/// 上一帧的姿态，绑在第 2 路，只有运动通道用。
pub(crate) const INSTANCES_WAS: VertexBufferLayout<'static> = VertexBufferLayout {
    attributes: &ROWS_WAS,
    ..INSTANCES
};

/// 一个形状在公共缓冲里的位置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Shape {
    first: u32,
    count: u32,
    base: i32,
}

/// 全部形状拼成一份顶点和一份索引。
#[derive(Debug, Default)]
struct Packed {
    vertices: Vec<u8>,
    indices: Vec<u32>,
    shapes: Vec<Shape>,
}

fn pack(meshes: &[MeshPart], layers: &LayerTable) -> Packed {
    let mut out = Packed::default();
    let mut base = 0;
    for m in meshes {
        let usable = m.is_valid() && !m.is_empty();
        out.shapes.push(Shape {
            first: out.indices.len() as u32,
            count: if usable { m.indices.len() as u32 } else { 0 },
            base,
        });
        if usable {
            out.vertices.extend(layers.pack(m.vertices.iter()));
            out.indices.extend(&m.indices);
            base += m.vertices.len() as i32;
        }
    }
    out
}

/// 画哪一部分实例。
#[derive(Clone, Copy)]
enum Pick {
    Seen,
    Casting,
}

impl Pick {
    fn of(self, run: &PartRun) -> Range<u32> {
        match self {
            Self::Seen => run.first + run.hidden..run.first + run.count,
            Self::Casting => run.first..run.first + run.casts,
        }
    }
}

struct Stock {
    vertices: Buffer,
    indices: Buffer,
    shapes: Vec<Shape>,
}

pub(super) struct Parts {
    stock: Option<Stock>,
    poses: [GrowBuffer; RING_SLOTS],
    ring: RingIndex,
    runs: Vec<PartRun>,
    order: u64,
    /// 上一帧画过的姿态：槽位和排列指纹。
    drawn: Option<(usize, u64)>,
    /// 上一帧往阴影图里画过会动的影子，这一帧要先擦掉。
    pub cast_before: bool,
}

impl Parts {
    pub fn new(device: &Device) -> Self {
        let usage = BufferUsages::VERTEX | BufferUsages::COPY_DST;
        Self {
            stock: None,
            poses: std::array::from_fn(|_| {
                GrowBuffer::new(device, "dynamic part poses", 64 * PART_BYTES as u64, usage)
            }),
            ring: RingIndex::default(),
            runs: Vec::new(),
            order: 0,
            drawn: None,
            cast_before: false,
        }
    }

    pub fn casts(&self) -> bool {
        self.stock.is_some() && self.runs.iter().any(|r| r.casts > 0)
    }

    /// 本帧的绘制次数。
    pub fn draws(&self) -> usize {
        let seen = |r: &&PartRun| !Pick::Seen.of(r).is_empty();
        self.runs.iter().filter(seen).count()
    }

    pub fn clear(&mut self) {
        self.runs.clear();
    }

    /// 换了渲染原点：上一帧的姿态对不上了。
    pub fn forget(&mut self) {
        self.runs.clear();
        self.drawn = None;
    }

    pub fn finish_frame(&mut self, cast: bool) {
        self.drawn = (!self.runs.is_empty()).then(|| (self.ring.current(), self.order));
        self.cast_before = cast;
    }

    fn draw(&self, pass: &mut RenderPass<'_>, pick: Pick) {
        let Some(stock) = self.stock.as_ref().filter(|_| !self.runs.is_empty()) else {
            return;
        };
        pass.set_vertex_buffer(0, stock.vertices.slice(..));
        pass.set_vertex_buffer(1, self.poses[self.ring.current()].buffer().slice(..));
        pass.set_index_buffer(stock.indices.slice(..), IndexFormat::Uint32);
        for run in &self.runs {
            let (instances, shape) = (pick.of(run), stock.shapes.get(run.shape as usize));
            if let Some(s) = shape.filter(|s| s.count > 0 && !instances.is_empty()) {
                pass.draw_indexed(s.first..s.first + s.count, s.base, instances);
            }
        }
    }
}

impl VoxelRenderer {
    /// 有没有上传过形状。换光影档位会重建渲染器，要重新上传。
    pub fn has_part_shapes(&self) -> bool {
        self.parts.stock.is_some()
    }

    /// 换掉全部形状，下标就是 [`PartRun::shape`]。只在造型或贴图变化时调用。
    pub fn set_part_shapes(&mut self, device: &Device, meshes: &[MeshPart]) {
        let packed = pack(meshes, &self.layers);
        self.parts.clear();
        self.parts.stock = (!packed.indices.is_empty()).then(|| {
            let buffer = |label, bytes: &[u8], usage| {
                let buffer = device.create_buffer(&BufferDescriptor {
                    label: Some(label),
                    size: bytes.len() as u64,
                    usage: usage | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.queue.write_buffer(&buffer, 0, bytes);
                buffer
            };
            Stock {
                vertices: buffer(
                    "dynamic part vertices",
                    &packed.vertices,
                    BufferUsages::VERTEX,
                ),
                indices: buffer(
                    "dynamic part indices",
                    bytemuck::cast_slice(&packed.indices),
                    BufferUsages::INDEX,
                ),
                shapes: packed.shapes,
            }
        });
    }

    /// 换掉这一帧的部件姿态。
    pub fn set_parts(&mut self, device: &Device, frame: &PartFrame) {
        let parts = &mut self.parts;
        parts.runs.clone_from(&frame.runs);
        parts.order = frame.order;
        if frame.is_empty() {
            return;
        }
        let [x, z] = self.origin.blocks().map(|v| v as f32);
        let bytes: Vec<u8> = frame
            .instances
            .iter()
            .flat_map(|i| {
                let mut local = *i;
                local.rows[0][3] -= x;
                local.rows[2][3] -= z;
                local.to_bytes()
            })
            .collect();
        let slot = parts.ring.advance();
        parts.poses[slot].write_bytes(device, &self.queue, &bytes);
    }

    /// 看得见的部件，写到与不透明区块相同的目标上。
    pub(super) fn draw_parts(&self, pass: &mut RenderPass<'_>) {
        let Some(pipeline) = self
            .active()
            .parts
            .as_ref()
            .filter(|_| self.parts.draws() > 0)
        else {
            return;
        };
        self.bind_solid(pass, pipeline);
        self.parts.draw(pass, Pick::Seen);
    }

    /// 同上，管线和绑定组由调用方设好。
    pub(super) fn draw_posed(&self, pass: &mut RenderPass<'_>) {
        self.parts.draw(pass, Pick::Seen);
    }

    /// 投影子的部件。管线和绑定组由调用方设好。
    pub(super) fn draw_part_shadows(&self, pass: &mut RenderPass<'_>) {
        self.parts.draw(pass, Pick::Casting);
    }

    /// 运动通道：同一批部件的本帧与上一帧姿态各绑一路。有机器进出画面的那一帧按静止处理。
    pub(crate) fn draw_moved_parts(&self, pass: &mut RenderPass<'_>) {
        let same = |(_, order): &(usize, u64)| *order == self.parts.order;
        if self.active().parts.is_none() {
            return;
        }
        if let Some((was, _)) = self.parts.drawn.filter(same) {
            pass.set_vertex_buffer(2, self.parts.poses[was].buffer().slice(..));
            self.parts.draw(pass, Pick::Seen);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::voxel::vertex::{ChunkVertex, VERTEX_BYTES};

    fn mesh(corners: usize) -> MeshPart {
        MeshPart {
            vertices: vec![ChunkVertex::from_bytes(&[0; VERTEX_BYTES]); corners],
            indices: (0..corners as u32).collect(),
        }
    }

    #[test]
    fn shapes_share_one_buffer_and_keep_their_own_numbering() {
        let packed = pack(
            &[mesh(3), MeshPart::default(), mesh(6)],
            &LayerTable::default(),
        );
        let shape = |first, count, base| Shape { first, count, base };
        assert_eq!(
            packed.shapes,
            [shape(0, 3, 0), shape(3, 0, 3), shape(3, 6, 3)]
        );
        assert_eq!(packed.indices[3..], [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn hidden_casters_go_only_into_the_shadow_map() {
        let run = PartRun {
            shape: 0,
            first: 10,
            hidden: 2,
            casts: 5,
            count: 9,
        };
        assert_eq!(Pick::Seen.of(&run), 12..19);
        assert_eq!(Pick::Casting.of(&run), 10..15);
    }
}
