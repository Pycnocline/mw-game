//! 加载范围之外的海。远景通道（见 [`crate::effect::SceneEffect::far_sea`]）画水底，这里全屏补上水面，
//! 只碰它做了记号、又没被近处水面盖住的像素。着色器在 `shaders/top/water_far.wgsl`。
use super::pipelines::LIGHT;
use super::Water;
use crate::effect::FarSea;
use crate::pipeline::{Output, DEPTH};
use crate::voxel::{deferred, VoxelRenderer};
use wgpu::*;

pub(super) fn pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    output: Output,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("far water"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("light_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("far_water_fs"),
            targets: &[
                Some(output.format.into()),
                Some(deferred::LAYERS[LIGHT].into()),
            ],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

impl VoxelRenderer {
    /// 远景通道留给水面来画的海，每帧给一次；没有就是 `None`。
    pub(crate) fn set_far_sea(&mut self, sea: Option<FarSea>) {
        self.water.far = sea;
    }

    /// 镜头在水里时看不到远海的水面，不画。
    pub(super) fn draw_far_sea(
        &self,
        pass: &mut RenderPass<'_>,
        far: &RenderPipeline,
        water: &Water,
    ) {
        if self.water.far.is_some() && !self.is_sunk() {
            self.bind(pass, far);
            pass.set_bind_group(2, &water.groups[0], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
