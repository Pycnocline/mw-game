//! 镜头在水里时的画面：全屏加上水的颜色、水底的光斑和水中的光柱，代替空气里的雾。
//! 着色器在 `shaders/top/water_sunk.wgsl`。
use crate::pipeline::Output;
use crate::voxel::effects::Effects;
use crate::voxel::{air, VoxelRenderer};
use glam::Vec3;
use mw_scene::voxel::submerged::Submerged;
use wgpu::*;

pub(super) fn pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    output: Output,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("sunk"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("light_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("sunk_fs"),
            targets: &[Some(output.format.into())],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

impl VoxelRenderer {
    /// 镜头是不是在水里，每帧给一次。只有最高档用。
    pub fn set_submerged(&mut self, over: Option<Submerged>) {
        self.water.over = over;
        if over.is_none() {
            self.water.sunk = None;
        }
    }

    /// 镜头是否浸在熔岩里；为真时雾效切换为橙红色极短视距。
    pub fn set_in_lava(&mut self, in_lava: bool) {
        self.water.in_lava = in_lava;
    }

    pub fn is_in_lava(&self) -> bool {
        self.water.in_lava
    }

    pub(in crate::voxel) fn fog(&self, sky_fog: [f32; 3], range: [f32; 2]) -> ([f32; 3], [f32; 2]) {
        if self.water.in_lava {
            ([0.72, 0.16, 0.02], [0.25, 2.5])
        } else {
            (sky_fog, range)
        }
    }

    pub(in crate::voxel) fn is_sunk(&self) -> bool {
        self.water.sunk.is_some()
    }

    /// 镜头在水里时，画水之前的深度；不在水里为 `None`。
    pub(crate) fn depth_behind_water(&self) -> Option<TextureView> {
        let (water, _) = self.wet().filter(|_| self.is_sunk())?;
        Some(water.behind.depth.create_view(&Default::default()))
    }

    /// 对上网格里真正画出来的水面高度和水色。镜头已经露出画出来的水面就不算在水里。
    pub(super) fn find_surface(&mut self, eye: Vec3) {
        let over = self.water.over.filter(|_| self.effects.has(Effects::WATER));
        self.water.sunk = over.and_then(|over| {
            let at = Vec3::new(eye.x, over.surface, eye.z);
            let drawn = self.water.levels.over(at);
            let mut surface = drawn.unwrap_or(over.surface);
            // 整格高的水面贴在冰或玻璃底下，旁边露天的水面比它低，不能拿来用。
            if over.surface.fract() == 0. {
                surface = over.surface;
            }
            (eye.y < surface).then_some([surface, over.sky, over.lamp, 0.])
        });
    }

    /// 给画好的场景加上水。镜头不在水里时什么也不做，返回 `false`，照常画雾。
    pub(crate) fn draw_sunk(&self, encoder: &mut CommandEncoder, color: &Texture) -> bool {
        let Some((water, pipelines)) = self.wet().filter(|_| self.water.sunk.is_some()) else {
            return false;
        };
        // 水面也画上去了，再复制一份颜色来读。深度留着画水之前的，好认出哪些像素是水。
        let to = water.behind.color.as_image_copy();
        encoder.copy_texture_to_texture(color.as_image_copy(), to, color.size());
        let view = color.create_view(&Default::default());
        let mut pass = air::begin(encoder, &view, LoadOp::Load);
        self.bind(&mut pass, &pipelines.sunk);
        pass.set_bind_group(2, &water.groups[1], &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::voxel::{pack::ShaderPack, textures::TileSet};
    use crate::Renderer;
    use mw_scene::voxel::submerged::Submerged;

    #[test]
    fn set_submerged_none_clears_over_and_sunk() {
        let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
            return;
        };
        gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
            .expect("着色器包");
        let (voxels, _) = gpu.voxels().expect("voxel renderer");
        voxels.set_submerged(Some(Submerged {
            surface: 63.0,
            sky: 1.0,
            lamp: 0.0,
        }));
        voxels.water.sunk = Some([63.0, 1.0, 0.0, 0.0]);
        assert!(voxels.is_sunk());

        voxels.set_submerged(None);
        assert!(voxels.water.over.is_none());
        assert!(!voxels.is_sunk());
        voxels.set_in_lava(true);
        assert!(voxels.is_in_lava());
        voxels.set_in_lava(false);
        assert!(!voxels.is_in_lava());
    }
}
