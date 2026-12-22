//! 方块破坏裂纹叠加层：10 层像素风贴图数组，各画质档位共用。
//! 着色器在 `shaders/crack.wgsl`；几何与裁剪 UV 由 [`mw_scene::scene::crack`] 生成。
mod fallback;
mod parts;

use super::VoxelRenderer;
use crate::pipeline::Output;
use mw_scene::scene::crack::{CrackOverlay, CRACK_STAGES};
use parts::{Parts, Vertex};
use wgpu::*;

#[cfg(test)]
pub(super) const SOURCE: &str = parts::SOURCE;

#[derive(Default)]
pub(super) struct Crack {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
    parts: Option<Parts>,
}

impl VoxelRenderer {
    /// 上传 10 阶段方块破坏裂纹贴图（`Rgba8Unorm`，正方形同尺寸）。
    pub fn set_crack_textures(
        &mut self,
        device: &Device,
        queue: &Queue,
        size: u32,
        layers: &[Vec<u8>],
    ) -> Result<(), String> {
        let want = (size as usize)
            .saturating_mul(size as usize)
            .saturating_mul(4);
        if size == 0 || layers.len() != CRACK_STAGES || layers.iter().any(|l| l.len() != want) {
            return Err("裂纹贴图须为 10 张同尺寸非空 RGBA 图像".into());
        }
        let parts = self
            .crack
            .parts
            .get_or_insert_with(|| Parts::new(device, queue, &self.globals));
        parts.set_textures(device, queue, &self.globals, size, layers);
        Ok(())
    }

    /// 设置这一帧要绘制的方块裂纹叠加层；传 `None` 清除。
    pub fn set_crack(&mut self, overlay: Option<&CrackOverlay>) {
        self.crack.vertices.clear();
        self.crack.indices.clear();
        let Some(ov) = overlay else {
            return;
        };
        let stage = u32::from(ov.stage.min((CRACK_STAGES - 1) as u8));
        self.crack
            .vertices
            .extend(ov.vertices.iter().map(|v| Vertex {
                pos: self.origin.local(v.pos.into()).to_array(),
                uv: v.uv,
                light: v.light,
                stage,
            }));
        self.crack.indices.extend_from_slice(&ov.indices);
    }

    /// 备好这一帧的裂纹管线与顶点缓冲，输出格式或采样数变化时自动重建。
    pub(crate) fn prepare_crack(&mut self, device: &Device, output: Output) {
        if self.crack.indices.is_empty() {
            return;
        }
        let parts = self
            .crack
            .parts
            .get_or_insert_with(|| Parts::new(device, &self.queue, &self.globals));
        parts.write_mesh(
            device,
            &self.queue,
            &self.crack.vertices,
            &self.crack.indices,
        );
        if parts
            .pipeline
            .as_ref()
            .is_none_or(|(was, _)| *was != output)
        {
            parts.pipeline = Some((output, parts.build(device, output)));
        }
    }

    /// 绘制裂纹叠加层（前向与延迟管线共用，不写深度）。
    pub(super) fn draw_crack(&self, pass: &mut RenderPass<'_>) {
        let count = self.crack.indices.len() as u32;
        let parts = self.crack.parts.as_ref().filter(|_| count > 0);
        if let Some((parts, (_, pipeline), vb, ib)) = parts.and_then(|p| {
            Some((
                p,
                p.pipeline.as_ref()?,
                p.vertex_buf.as_ref()?,
                p.index_buf.as_ref()?,
            ))
        }) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &parts.group, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }
}

impl crate::Renderer {
    /// 把资源包加载的 10 阶段裂纹贴图交给体素渲染器。
    pub fn set_crack_textures(&mut self, size: u32, layers: &[Vec<u8>]) -> Result<(), String> {
        let Some(voxel) = self.voxel.as_mut() else {
            return Err("体素渲染器尚未开启".into());
        };
        voxel.set_crack_textures(&self.screen.device, &self.screen.queue, size, layers)
    }
}
