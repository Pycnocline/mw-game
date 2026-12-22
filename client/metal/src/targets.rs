//! 原生 Metal 离屏渲染附件与相机抖动/重投影历史管理。
use glam::{DMat4, DVec3, Mat4, Vec2, Vec3};
use mw_scene::scene::Frame;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};

/// 近裁剪面（与 `mw-graphics` 保持一致，深度范围 near=0, far=1）。
pub(crate) const NEAR: f32 = 0.035;
/// 默认远裁剪面。
pub(crate) const DEFAULT_FAR: f32 = 220.0;
/// 相邻帧移动距离超过此阈值视为传送并重置时域历史。
const JUMP_THRESHOLD: f64 = 8.0;

/// 场景渲染与超分管线使用的原生 Metal 离屏纹理集合。
pub(crate) struct Targets {
    pub(crate) render_size: [u32; 2],
    pub(crate) output_size: [u32; 2],
    pub(crate) scene_color: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) scene_depth: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) scene_motion: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) scene_reactive: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) upscaled_color: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) prev_display_color: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) interp_output: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) has_prev_display: bool,
}

impl Targets {
    /// 按给定绘制分辨率与输出分辨率分配全部私有显存纹理。
    pub(crate) fn new(
        device: &ProtocolObject<dyn MTLDevice>,
        render_size: [u32; 2],
        output_size: [u32; 2],
    ) -> Result<Self, String> {
        let rw = render_size[0].max(1);
        let rh = render_size[1].max(1);
        let ow = output_size[0].max(1);
        let oh = output_size[1].max(1);
        let color_usage = MTLTextureUsage::RenderTarget
            | MTLTextureUsage::ShaderRead
            | MTLTextureUsage::ShaderWrite;
        let depth_usage = MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead;

        Ok(Self {
            render_size: [rw, rh],
            output_size: [ow, oh],
            scene_color: alloc_tex(device, MTLPixelFormat::RGBA16Float, rw, rh, color_usage)?,
            scene_depth: alloc_tex(device, MTLPixelFormat::Depth32Float, rw, rh, depth_usage)?,
            scene_motion: alloc_tex(device, MTLPixelFormat::RG16Float, rw, rh, color_usage)?,
            scene_reactive: alloc_tex(device, MTLPixelFormat::R8Unorm, rw, rh, color_usage)?,
            upscaled_color: alloc_tex(device, MTLPixelFormat::RGBA16Float, ow, oh, color_usage)?,
            prev_display_color: alloc_tex(
                device,
                MTLPixelFormat::RGBA16Float,
                ow,
                oh,
                color_usage,
            )?,
            interp_output: alloc_tex(device, MTLPixelFormat::RGBA16Float, ow, oh, color_usage)?,
            has_prev_display: false,
        })
    }
}

fn alloc_tex(
    device: &ProtocolObject<dyn MTLDevice>,
    format: MTLPixelFormat,
    width: u32,
    height: u32,
    usage: MTLTextureUsage,
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    // SAFETY: 尺寸 >= 1，像素格式有效。
    let desc = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            format,
            width as usize,
            height as usize,
            false,
        )
    };
    desc.setStorageMode(MTLStorageMode::Private);
    desc.setUsage(usage);
    device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| format!("分配原生 Metal 纹理失败 ({format:?} {width}x{height})"))
}

/// 单帧相机参数与时域历史步进结果。
pub(crate) struct CameraStep {
    pub(crate) eye: Vec3,
    pub(crate) fovy_rad: f32,
    pub(crate) aspect: f32,
    pub(crate) far: f32,
    pub(crate) jitter: Vec2,
    pub(crate) eye_proj_jittered: Mat4,
    pub(crate) unjittered_vp: Mat4,
    pub(crate) prev_unjittered_vp: Mat4,
    pub(crate) inv_eye_proj: Mat4,
    pub(crate) prev_sky_vp: Mat4,
    pub(crate) reset: bool,
    pub(crate) delta_time: f32,
}

#[derive(Clone, Copy)]
struct PrevCamera {
    eye: Vec3,
    unjittered_vp: Mat4,
    sky_vp: Mat4,
    seconds: f32,
}

/// 跟踪相机帧间历史、Halton 子像素抖动与传送重置。
#[derive(Default)]
pub(crate) struct CameraHistory {
    prev: Option<PrevCamera>,
    frame_index: u32,
}

impl CameraHistory {
    /// 重置时域历史（分辨率变更或切换超分模式时调用）。
    pub(crate) fn reset(&mut self) {
        self.prev = None;
        self.frame_index = 0;
    }

    /// 计算当前帧的投影矩阵、子像素抖动和上一帧重投影矩阵。
    pub(crate) fn step(
        &mut self,
        frame: &Frame<'_>,
        render_size: [u32; 2],
        output_size: [u32; 2],
        enable_jitter: bool,
    ) -> CameraStep {
        let aspect = output_size[0].max(1) as f32 / output_size[1].max(1) as f32;
        let fovy_rad = compute_fovy(frame.fov, aspect);
        let far = if frame.far > 0.0 {
            frame.far
        } else {
            DEFAULT_FAR
        };
        let forward = if frame.forward.length_squared() > 1e-6 {
            frame.forward.normalize()
        } else {
            Vec3::NEG_Z
        };
        let up = if frame.up.length_squared() > 1e-6 {
            frame.up.normalize()
        } else {
            Vec3::Y
        };

        let proj_d = DMat4::perspective_rh(fovy_rad.into(), aspect.into(), NEAR.into(), far.into());
        let eye_rel_d = proj_d * DMat4::look_to_rh(DVec3::ZERO, forward.into(), up.into());
        let sky_vp = eye_rel_d.as_mat4();
        let unjittered_vp = Mat4::perspective_rh(fovy_rad, aspect, NEAR, far)
            * Mat4::look_to_rh(frame.eye, forward, up);

        let jitter = if enable_jitter {
            let phases = halton_phases(render_size[0], output_size[0]);
            halton_jitter(self.frame_index, phases)
        } else {
            Vec2::ZERO
        };
        let ndc_offset = jitter * Vec2::new(2.0, -2.0)
            / Vec2::new(render_size[0].max(1) as f32, render_size[1].max(1) as f32);
        let shift =
            DMat4::from_translation(DVec3::new(ndc_offset.x.into(), ndc_offset.y.into(), 0.0));
        let eye_proj_jittered = (shift * eye_rel_d).as_mat4();
        let inv_eye_proj = eye_proj_jittered.inverse();

        let kept = self
            .prev
            .filter(|p| DVec3::from(p.eye).distance(DVec3::from(frame.eye)) <= JUMP_THRESHOLD);
        let (prev_unjittered_vp, prev_sky_vp, reset, delta_time) = match kept {
            Some(p) => {
                let dt = (frame.seconds - p.seconds).clamp(1.0 / 240.0, 0.25);
                (p.unjittered_vp, p.sky_vp, false, dt)
            }
            None => (unjittered_vp, sky_vp, true, 1.0 / 60.0),
        };

        self.prev = Some(PrevCamera {
            eye: frame.eye,
            unjittered_vp,
            sky_vp,
            seconds: frame.seconds,
        });
        self.frame_index = self.frame_index.wrapping_add(1);

        CameraStep {
            eye: frame.eye,
            fovy_rad,
            aspect,
            far,
            jitter,
            eye_proj_jittered,
            unjittered_vp,
            prev_unjittered_vp,
            inv_eye_proj,
            prev_sky_vp,
            reset,
            delta_time,
        }
    }
}

fn compute_fovy(fov_degrees: f32, aspect: f32) -> f32 {
    if fov_degrees > 0.0 {
        fov_degrees.clamp(30.0, 120.0).to_radians()
    } else {
        2.0 * (0.87 / aspect).clamp(0.54, 0.97).atan()
    }
}

fn halton_phases(render_w: u32, output_w: u32) -> u32 {
    let ratio = output_w.max(1) as f32 / render_w.max(1) as f32;
    ((8.0 * ratio * ratio).ceil() as u32).max(1)
}

fn halton_jitter(index: u32, phases: u32) -> Vec2 {
    let radical = |mut i: u32, base: u32| {
        let (mut f, mut r) = (1.0f32, 0.0f32);
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    };
    let i = index % phases + 1;
    Vec2::new(radical(i, 2) - 0.5, radical(i, 3) - 0.5)
}
