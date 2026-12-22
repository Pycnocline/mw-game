//! 最高档的灯影：离相机最近的几盏灯各有六面小阴影图。灯和它周围的区块都没变时沿用旧图。
//! 着色器在 `shaders/top/lamps.wgsl`。
use super::batch::{record_plan, BatchPlan};
use super::effects::Effects;
use super::facing::Facing;
use super::select::{self, NearFar};
use super::VoxelRenderer;
use crate::gpu_timer::GpuTimer;
use crate::pipeline::DEPTH;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mw_scene::voxel::Frustum;
use pick::{Entry, Roster};
use wgpu::*;

mod cube;
mod pick;

/// 同时有影子的灯数。与 `EDGE` 都和着色器里的同名常量一致。
const LAMPS: usize = 8;
/// 没有图、沿体素网格查遮挡的灯最多几盏，也要和着色器一致。
const MORE: usize = 56;
const EDGE: u32 = 256;
/// 动态偏移要求的对齐。
const STRIDE: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    faces: [[f32; 16]; 6],
    lamps: [Entry; LAMPS],
    more: [Entry; MORE],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Face {
    view_proj: [f32; 16],
    at: [f32; 4],
    pad: [f32; 44],
}

#[derive(Clone)]
pub(super) struct Layout {
    face: BindGroupLayout,
    pub maps: BindGroupLayout,
    pub cast: PipelineLayout,
}

pub(super) struct LampMaps {
    layers: Vec<TextureView>,
    faces: Buffer,
    face_group: BindGroup,
    lamps: Buffer,
    pub group: BindGroup,
    roster: Roster,
    order: NearFar,
    plan: BatchPlan,
    scratch: select::Scratch,
}

impl Layout {
    pub fn new(
        device: &Device,
        globals: &BindGroupLayout,
        tiles: &BindGroupLayout,
        origins: &BindGroupLayout,
    ) -> Self {
        let uniform = |dynamic, visibility| BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let group = |label, entries: &[_]| {
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let face = group("lamp face", &[uniform(true, ShaderStages::VERTEX)]);
        let maps = group(
            "lamp maps",
            &[
                uniform(false, ShaderStages::FRAGMENT),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        );
        let cast = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("lamp shadow"),
            bind_group_layouts: &[Some(globals), Some(tiles), Some(origins), Some(&face)],
            immediate_size: 0,
        });
        Self { face, maps, cast }
    }
}

impl LampMaps {
    /// 灯的位置换了记法（渲染原点挪了），图全部重画。
    pub fn forget(&mut self) {
        self.roster = Roster::default();
    }

    pub fn new(device: &Device, layout: &Layout) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("voxel lamp shadow maps"),
            size: Extent3d {
                width: EDGE,
                height: EDGE,
                depth_or_array_layers: LAMPS as u32 * 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = |base, count, dimension| {
            texture.create_view(&TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: base,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let buffer = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let layers = LAMPS as u32 * 6;
        let faces = buffer("voxel lamp faces", STRIDE * u64::from(layers));
        let lamps = buffer("voxel lamps", std::mem::size_of::<Block>() as u64);
        let face_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("lamp face"),
            layout: &layout.face,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &faces,
                    offset: 0,
                    size: BufferSize::new(STRIDE),
                }),
            }],
        });
        let whole = view(0, layers, TextureViewDimension::D2Array);
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("lamp maps"),
            layout: &layout.maps,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: lamps.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&whole),
                },
            ],
        });
        Self {
            layers: (0..layers)
                .map(|k| view(k, 1, TextureViewDimension::D2))
                .collect(),
            faces,
            face_group,
            lamps,
            group,
            roster: Roster::default(),
            order: NearFar::default(),
            plan: BatchPlan::default(),
            scratch: select::Scratch::default(),
        }
    }
}

impl VoxelRenderer {
    /// 选灯并重画变了的灯影。在 `prepare` 之后、打光之前调用。
    pub(crate) fn draw_lamps(
        &mut self,
        encoder: &mut CommandEncoder,
        eye: Vec3,
        timer: Option<&GpuTimer>,
    ) {
        let wanted = self.effects.has(Effects::LAMP) && self.effects.has(Effects::SHADOW);
        let Some(maps) = self.shadow.as_mut().and_then(|s| s.lamps.as_mut()) else {
            return;
        };
        let Some(pipeline) = &self.pipelines.lamp_shadow else {
            return;
        };
        let turned = cube::projections();
        let mut block = Block {
            faces: turned.map(|m| m.to_cols_array()),
            more: [Entry::zeroed(); MORE],
            lamps: [Entry::zeroed(); LAMPS],
        };
        if !wanted {
            self.queue
                .write_buffer(&maps.lamps, 0, bytemuck::bytes_of(&block));
            return;
        }
        for (slot, now) in maps.roster.choose(&self.chunks, eye) {
            let Some(held) = &mut maps.roster.held[slot] else {
                continue;
            };
            held.drawn = Some(now);
            let at = Vec3::from(held.lamp.at);
            let reach = f32::from(held.lamp.level) + 1.;
            let faces = turned.map(|m| Face {
                view_proj: m.to_cols_array(),
                at: at.extend(0.).into(),
                pad: [0.; 44],
            });
            let first = slot * 6;
            let start = STRIDE * first as u64;
            self.queue
                .write_buffer(&maps.faces, start, bytemuck::cast_slice(&faces));
            for (k, m) in turned.iter().enumerate() {
                let sees = Frustum::from_view_proj(*m * Mat4::from_translation(-at));
                let chunks = &self.chunks;
                let casters = (0..chunks.len() as u32).filter(|&s| {
                    let [x, y, z, _] = chunks.origins()[s as usize];
                    let (low, high) = select::mesh_box([x, y, z]);
                    let nearest = at.clamp(low.into(), high.into());
                    nearest.distance(at) <= reach && sees.intersects_aabb(low, high)
                });
                maps.order.sort(chunks, at, casters);
                select::plan_opaque(
                    chunks,
                    &maps.order,
                    Facing::Eye(at),
                    &mut maps.scratch,
                    &mut maps.plan,
                );
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("lamp shadow"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &maps.layers[first + k],
                        depth_ops: Some(Operations {
                            load: LoadOp::Clear(1.),
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                for (i, group) in self.groups.iter().enumerate() {
                    pass.set_bind_group(i as u32, group, &[]);
                }
                let offset = (start + STRIDE * k as u64) as u32;
                pass.set_bind_group(3, &maps.face_group, &[offset]);
                record_plan(&mut pass, &self.arena, &maps.plan, None);
            }
        }
        block.lamps = maps.roster.entries();
        maps.roster.rest(&mut block.more);
        self.queue
            .write_buffer(&maps.lamps, 0, bytemuck::bytes_of(&block));
        if let Some(t) = timer {
            t.mark(encoder, "lamps");
        }
    }
}
