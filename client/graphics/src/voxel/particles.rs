//! 通用粒子 GPU 通道：实例化公告板绘制，管线按需创建，0 粒子时不建管线也不绘制。
//! 支持方块图集子区域与内置小粒子图集，光照取粒子所在格方块光/天空光，并输出超分反应遮罩。

mod atlas;
mod parts;

use super::layers;
use super::VoxelRenderer;
use crate::pipeline::Output;
use crate::targets::{MOTION, REACTIVE};
use mw_scene::voxel::particles::{Particle, ParticleSource};
use parts::{Instance, Parts};
use wgpu::*;

#[cfg(test)]
pub(super) const SOURCE: &str = parts::SOURCE;

#[derive(Default)]
pub(super) struct Particles {
    instances: Vec<Instance>,
    parts: Option<Parts>,
}

impl VoxelRenderer {
    /// 上传本帧待绘制粒子列表；传空切片则本帧跳过粒子通道。
    pub fn set_particles(&mut self, particles: &[Particle]) {
        self.particles.instances.clear();
        self.particles.instances.reserve(particles.len());
        for p in particles {
            let local = self
                .origin
                .local(glam::DVec3::from_array(p.pos.map(f64::from)));
            let (kind, layer) = match p.source {
                ParticleSource::BlockTile(slot) => {
                    let mapped = usize::from(self.layers.layer(slot));
                    if mapped >= layers::PAGE {
                        (1u32, (mapped - layers::PAGE) as u32)
                    } else {
                        (0u32, mapped as u32)
                    }
                }
                ParticleSource::Sprite(sprite) => (2u32, u32::from(sprite.layer())),
            };
            let packed_light = (u32::from(p.block_light) << 8) | u32::from(p.sky_light);
            self.particles.instances.push(Instance {
                pos_size: [local.x, local.y, local.z, p.current_size()],
                uv_rect: p.uv,
                color: p.current_color(),
                meta: [kind, layer, packed_light, p.spin.to_bits()],
            });
        }
    }

    /// 立即清空待绘制粒子（返回标题或关闭粒子设置时调用）。
    pub fn clear_particles(&mut self) {
        self.particles.instances.clear();
    }

    /// 当前待绘制的粒子实例数量。
    pub fn particle_instance_count(&self) -> usize {
        self.particles.instances.len()
    }

    /// 按需准备粒子管线与实例缓冲；0 粒子时直接跳过。
    pub(crate) fn prepare_particles(&mut self, device: &Device, output: Output, wide: bool) {
        if self.particles.instances.is_empty() {
            return;
        }
        let parts = self.particles.parts.get_or_insert_with(|| {
            Parts::new(device, &self.queue, &self.globals, self.surfaces.tiles())
        });
        parts.upload(device, &self.queue, &self.particles.instances);
        if parts.color.as_ref().is_none_or(|(was, _)| *was != output) {
            let target = Some(ColorTargetState {
                format: output.format,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::COLOR,
            });
            let made = parts.pipeline(device, "particle_fs", output.samples, &[target]);
            parts.color = Some((output, made));
        }
        if wide && parts.mask.is_none() {
            let target = |format, write_mask| {
                Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask,
                })
            };
            let targets = [
                target(MOTION, ColorWrites::empty()),
                target(REACTIVE, ColorWrites::ALL),
            ];
            parts.mask = Some(parts.pipeline(device, "particle_mask", 1, &targets));
        }
    }

    /// 在半透明通道内绘制粒子，位于烟羽/光束之后、雨丝之前。
    pub(super) fn draw_particles(&self, pass: &mut RenderPass<'_>) {
        let count = self.particles.instances.len() as u32;
        let parts = self.particles.parts.as_ref().filter(|_| count > 0);
        if let Some((parts, (_, pipeline))) = parts.and_then(|p| Some((p, p.color.as_ref()?))) {
            parts.draw(pass, pipeline, count);
        }
    }

    /// 在运动通道里把粒子标成每帧更新。
    pub(crate) fn draw_particles_mask(&self, pass: &mut RenderPass<'_>) {
        let count = self.particles.instances.len() as u32;
        let parts = self.particles.parts.as_ref().filter(|_| count > 0);
        if let Some((parts, pipeline)) = parts.and_then(|p| Some((p, p.mask.as_ref()?))) {
            parts.draw(pass, pipeline, count);
        }
    }
}

#[cfg(test)]
mod tests;
