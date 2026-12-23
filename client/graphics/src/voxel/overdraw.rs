//! 重复绘制图：把可见区块按同样的次序另画一遍，每着色一次加一。
//!
//! 数的是不透明区块、模型、部件和半透明区块，包括被贴图镂空掉的像素；不含天空、雨、
//! 能量光束、远景和界面。镂空像素只数最前面那层实心面之前的，更靠后但画得更早的会漏掉，
//! 所以树叶处是下限。最高档的冰实际分三遍画，这里只算一遍。开着遮挡剔除时仍按没剔除的数。
use super::batch;
use super::pack::{ShaderPack, Tier};
use super::parts::INSTANCES;
use super::pipeline_set::{Layouts, VERTICES};
use super::VoxelRenderer;
use crate::peek::Show;
use crate::pipeline::{Output, DEPTH};
use crate::targets::texture;
use wgpu::*;

const FORMAT: TextureFormat = TextureFormat::R16Float;

/// 看重复绘制图时才有的贴图和管线。
pub(crate) struct Counter {
    tier: Tier,
    size: [u32; 2],
    count: TextureView,
    depth: TextureView,
    /// 先数画上去的，再数镂空掉的；每组依次画区块和部件。
    solid: [[RenderPipeline; 2]; 2],
    clear: RenderPipeline,
}

/// 计数管线的着色器：当前这套包后面接计数的片元。`dual` 见 [`ShaderPack::compiled`]。
pub(super) fn source(pack: &ShaderPack, varying: &str, dual: bool) -> String {
    let tail = include_str!("shaders/count.wgsl").replace("VARYING", varying);
    pack.compiled(dual) + &tail
}

/// 一条计数管线怎么画。
struct Way<'a> {
    entries: (&'a str, &'a str),
    buffers: &'a [VertexBufferLayout<'a>],
    cull: bool,
    write: bool,
    holes: bool,
}

impl Counter {
    fn new(device: &Device, layouts: &Layouts, pack: &ShaderPack, size: [u32; 2]) -> Self {
        let deferred = pack.caps().deferred;
        let (varying, vs, part, clear) = if deferred {
            ("Solid", "solid_vs", "part_solid_vs", "clear_vs")
        } else {
            ("Out", "vs", "part_vs", "vs")
        };
        let dual = device.features().contains(Features::DUAL_SOURCE_BLENDING);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("peek count"),
            source: ShaderSource::Wgsl(source(pack, varying, dual).into()),
        });
        let make = |way: Way<'_>| {
            let constants = [("holes", f64::from(u8::from(way.holes)))];
            let cut = way.entries.1 == "count_fs";
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("peek count"),
                layout: Some(&layouts.base),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(way.entries.0),
                    buffers: way.buffers,
                    compilation_options: Default::default(),
                },
                primitive: PrimitiveState {
                    cull_mode: way.cull.then_some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(way.write),
                    depth_compare: Some(CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(way.entries.1),
                    targets: &[Some(ColorTargetState {
                        format: FORMAT,
                        blend: Some(ADD),
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: PipelineCompilationOptions {
                        constants: if cut { &constants } else { &[] },
                        ..Default::default()
                    },
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let solid = [false, true].map(|holes| {
            [(vs, &[VERTICES][..]), (part, &[VERTICES, INSTANCES])].map(|(vs, buffers)| {
                make(Way {
                    entries: (vs, "count_fs"),
                    buffers,
                    cull: true,
                    write: !holes,
                    holes,
                })
            })
        });
        let clear = make(Way {
            entries: (clear, "count_clear_fs"),
            buffers: &[VERTICES],
            cull: false,
            write: false,
            holes: false,
        });
        let target = |label, format| {
            let output = Output { format, samples: 1 };
            texture(device, label, size, output, TextureUsages::TEXTURE_BINDING)
                .create_view(&Default::default())
        };
        Self {
            tier: pack.tier,
            size,
            count: target("peek count", FORMAT),
            depth: target("peek depth", DEPTH),
            solid,
            clear,
        }
    }
}

const ADD: BlendState = {
    let sum = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    BlendState {
        color: sum,
        alpha: sum,
    }
};

impl VoxelRenderer {
    /// 资源包自带的着色器不知道镂空怎么判断，数不了。
    pub(crate) fn can_count(&self) -> bool {
        self.pack.is_builtin()
    }

    /// 数一遍这一帧，返回次数图。
    pub(crate) fn count<'a>(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        size: [u32; 2],
        kept: &'a mut Option<Counter>,
    ) -> Option<(&'a TextureView, Show)> {
        if !self.can_count() {
            return None;
        }
        if !kept
            .as_ref()
            .is_some_and(|c| c.tier == self.pack.tier && c.size == size)
        {
            *kept = None;
        }
        let counter =
            kept.get_or_insert_with(|| Counter::new(device, &self.layouts, &self.pack, size));
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("peek count"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: &counter.count,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &counter.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        for [chunks, parts] in &counter.solid {
            self.count_solid(&mut pass, chunks, parts);
        }
        self.bind(&mut pass, &counter.clear);
        batch::record_plan(
            &mut pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_clear_spaces(&mut pass, 2);
        drop(pass);
        Some((&counter.count, Show::Count))
    }

    /// 次序和 [`VoxelRenderer::draw_opaque`]、[`VoxelRenderer::draw_models`] 相同，玻璃的边框很细，不计。
    fn count_solid(
        &self,
        pass: &mut RenderPass<'_>,
        chunks: &RenderPipeline,
        parts: &RenderPipeline,
    ) {
        self.bind(pass, chunks);
        batch::record_plan(
            pass,
            &self.arena,
            &self.selection.opaque,
            self.opaque_args(),
        );
        self.record_spaces(pass);
        if self.dynamic.has_draw() {
            pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
            self.dynamic.draw(pass);
        }
        if self.parts.draws() > 0 {
            self.bind(pass, parts);
            self.draw_posed(pass);
        }
    }
}
