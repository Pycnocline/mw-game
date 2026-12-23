//! 主通道之后的两步：时域超分，以及把画面写到窗口。
use crate::motion::Movers;
use crate::post::blur::{Blur, Detail, Shot};
use crate::post::Look;
use crate::shading::DepthBlur;
use crate::upscale::Inputs;
use crate::view::{Lens, Step, NEAR};
use crate::voxel::effects::Effects;
use crate::Renderer;
use wgpu::*;

/// 玩的时候景深对焦最近按这么多格算：在屋里看脚边，对面的墙也是清楚的。
const PLAY_FOCUS: f32 = 8.;

impl Renderer {
    /// 把场景颜色写到窗口：线性亮度走后处理，其余直接铺。`upscaled` 时读放大后的结果，
    /// `wide` 表示它是显示空间的宽格式。
    pub(super) fn finish(
        &mut self,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        (upscaled, wide): (bool, bool),
        (delta_ms, far): (f32, f32),
    ) {
        let stage = &mut self.stage;
        let t = &stage.targets;
        let finished = match &t.temporal {
            Some(images) if upscaled => Some(&images.result),
            _ => t.scene.as_ref(),
        };
        let Some(image) = finished else { return };
        let s = &self.screen;
        let Some(post) = &mut stage.post else {
            stage
                .blit
                .draw(&s.device, encoder, &image.view, target, wide);
            return;
        };
        let effects = self.voxel.as_ref().map(|v| v.effects).unwrap_or_default();
        let film = self.voxel.as_ref().is_some_and(|v| v.caps().deferred);
        let look = Look {
            bloom: if self.glow && effects.has(Effects::BLOOM) {
                Look::default().bloom
            } else {
                0.
            },
            // 最高档的明暗差有几百倍，离不开自动曝光；光晕开关只管光晕。
            metering: (self.glow || film) && effects.has(Effects::EXPOSURE),
            film,
        };
        if s.present_mode().is_none() {
            // 离屏截图只画一两帧，曝光直接到位，结果才可重复。
            post.reset();
        }
        let color = if film && self.depth_blur != DepthBlur::Off {
            if post.blur.is_none() {
                match crate::guarded(&s.device, || Blur::new(&s.device, Detail::BEST)) {
                    Ok(blur) => post.blur = Some(blur),
                    Err(e) => {
                        eprintln!("景深不可用，已关闭：{e}");
                        self.depth_blur = DepthBlur::Off;
                    }
                }
            }
            if let Some(blur) = post.blur.as_mut() {
                // 在水里时按水后面的东西对焦：头顶的水面近在眼前，看的却是它映出和透出的东西。
                // 水里本来就看不远，再虚就什么都看不清了。
                let sunk = self.voxel.as_ref().and_then(|v| v.depth_behind_water());
                let shot = Shot {
                    color: &image.view,
                    depth: sunk.as_ref().unwrap_or(&t.depth.view),
                    far,
                    open: match (&sunk, self.depth_blur) {
                        (Some(_), DepthBlur::Photo) => [0.3, 0.3],
                        (Some(_), _) => [0.3, 0.],
                        // 前景虚得轻些：近处的水纹和花草是画面的一部分，虚满了只剩色块。
                        (None, DepthBlur::Photo) => [1., 0.4],
                        (None, _) => [1., 0.],
                    },
                    closest: match (&sunk, self.depth_blur) {
                        (None, DepthBlur::Background) => PLAY_FOCUS,
                        _ => 0.,
                    },
                    size: s.size,
                    delta_ms,
                };
                &blur.draw(&s.device, &s.queue, encoder, &shot)
            } else {
                &image.view
            }
        } else {
            post.blur = None;
            &image.view
        };
        let views = (color, target);
        post.draw(&s.device, &s.queue, encoder, views, s.size, look, delta_ms);
    }

    /// 写运动信息并放大。返回结果是否可用；不可用时这一帧直接拉伸，之后改用普通放大。
    pub(super) fn upscale(
        &mut self,
        encoder: &mut CommandEncoder,
        earlier: &mut Vec<CommandBuffer>,
        lens: &Lens,
        (step, delta_ms): (&Step, f32),
    ) -> bool {
        let s = &self.screen;
        let sharpness = self.stage.quality().sharpness;
        let exposure = self.stage.post.as_ref().map(|p| p.exposure().clone());
        let Some((kit, t)) = self.stage.kit() else {
            return false;
        };
        let (Some(images), Some(scene)) = (&t.temporal, &t.scene) else {
            return false;
        };
        let movers = Movers {
            mesh: &self.mesh,
            cubes: &self.moving,
            voxels: self.voxel.as_ref().filter(|v| v.has_chunks()),
            mirrors: self
                .voxel
                .as_ref()
                .filter(|v| v.mirrors_movers())
                .map(|_| &scene.view),
        };
        kit.motion.record(
            &s.device,
            &s.queue,
            encoder,
            (&t.depth.view, images),
            &step.reprojection,
            &movers,
        );
        let inputs = Inputs {
            color: &scene.texture,
            exposure: exposure.as_ref(),
            depth: &t.depth.texture,
            motion: &images.motion.texture,
            reactive: &images.reactive.texture,
            result: &images.result.texture,
            moving: step.reprojection.eye[..3] != step.reprojection.eye_was[..3]
                || step.reprojection.now != step.reprojection.was,
            reprojection: step.reprojection.world,
            jitter: step.jitter.to_array(),
            near: NEAR,
            far: lens.far,
            fovy: lens.fovy,
            delta_ms,
            sharpness,
            reset: step.reset,
        };
        #[cfg(feature = "training-capture")]
        if let Some(probe) = &mut self.probe {
            probe.record(&s.device, encoder, earlier, &inputs);
        }
        match kit.upscaler.record(encoder, &inputs) {
            Ok(None) => true,
            Ok(Some(own)) => {
                // 已录的部分先收尾，后面的内容录进新的编码器。
                let rest = s.device.create_command_encoder(&Default::default());
                earlier.push(std::mem::replace(encoder, rest).finish());
                earlier.push(own);
                true
            }
            Err(why) => {
                self.stage.fail(why);
                false
            }
        }
    }
}
