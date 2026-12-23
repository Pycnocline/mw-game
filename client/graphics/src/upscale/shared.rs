//! 各家显卡通用的时域放大，由 `wgpu-ffx` 提供。
//!
//! 着色器以 SPIR-V 直接交给驱动：其中一步用到 `wgpu` 的转换器不接受的贴图一致性修饰，
//! 所以目前只在 Vulkan 上可用。其他后端由 [`Shared::missing`] 给出原因，改用普通放大。
use super::{dilate::Dilate, Inputs, Upscaler};
use crate::pipeline::{Output, DEPTH};
use crate::targets::{texture, MOTION, REACTIVE, WIDE};
use wgpu::*;
use wgpu_ffx::{
    FsrContext, FsrContextFlags, FsrContextInfo, FsrDispatchFlags, FsrDispatchInfo, FsrView,
};

/// 设备支持时要申请的特性。
pub const FEATURES: Features = Features::PASSTHROUGH_SHADERS
    .union(Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
    .union(Features::TEXTURE_FORMAT_16BIT_NORM)
    .union(Features::FLOAT32_FILTERABLE)
    .union(Features::CLEAR_TEXTURE);
/// 一个计算着色器里最多同时写几张贴图。
pub const STORAGE_TEXTURES: u32 = 8;
/// 绘制尺寸的下限，每条边。再小时算法内部的亮度金字塔层数不够，会出校验错误。
pub const SMALLEST: u32 = 128;
/// 算法拒绝过近的裁剪面。把长度单位缩小十倍，深度缓冲的值不变，距离就都在它接受的范围里。
const UNITS: f32 = 10.;

pub struct Shared {
    device: Device,
    context: FsrContext,
    view: FsrView,
    sizes: [[u32; 2]; 2],
    dilate: Dilate,
    scratch: Scratch,
}

/// 算法要求调用方提供的中间资源，外加一张扩张过的运动贴图。
struct Scratch {
    depth: Texture,
    motion: Texture,
    dilated: Texture,
    previous: Buffer,
}

impl Shared {
    /// 设备缺什么；`None` 表示可用。
    pub fn missing(device: &Device, backend: Backend) -> Option<&'static str> {
        if backend != Backend::Vulkan {
            Some("当前图形后端不支持超分")
        } else if !device.features().contains(FEATURES)
            || device.limits().max_storage_textures_per_shader_stage < STORAGE_TEXTURES
        {
            Some("显卡或驱动不支持超分需要的贴图写入")
        } else {
            None
        }
    }

    /// 编译管线，并用一组小贴图完整跑两帧。任何校验错误都在这里返回，不会留到正式画面。
    pub fn new(device: &Device, queue: &Queue, linear: bool) -> Result<Self, String> {
        let scope = device.push_error_scope(ErrorFilter::Validation);
        let context = FsrContext::new(FsrContextInfo {
            device: device.clone(),
            flags: if linear {
                FsrContextFlags::HIGH_DYNAMIC_RANGE
            } else {
                FsrContextFlags::empty()
            },
        });
        let sizes = [[SMALLEST; 2], [SMALLEST * 2; 2]];
        let view = context.create_view(queue, sizes[0], sizes[1]);
        let mut made = Self {
            device: device.clone(),
            context,
            view,
            sizes,
            dilate: Dilate::new(device),
            scratch: Scratch::new(device, sizes[0]),
        };
        let tried = made.rehearse(queue, linear);
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(e.to_string()),
            None => tried.map(|()| made),
        }
    }

    fn rehearse(&mut self, queue: &Queue, linear: bool) -> Result<(), String> {
        let [render, display] = self.sizes;
        let make = |format, size, extra| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING | extra;
            texture(&self.device, "rehearsal", size, output, usage)
        };
        let none = TextureUsages::empty();
        let [color, depth, motion, reactive] =
            [WIDE, DEPTH, MOTION, REACTIVE].map(|f| make(f, render, none));
        let result = make(WIDE, display, TextureUsages::STORAGE_BINDING);
        let exposure = linear.then(|| make(crate::post::EXPOSURE, [1; 2], none));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for reset in [true, false] {
            let inputs = Inputs {
                color: &color,
                exposure: exposure.as_ref(),
                depth: &depth,
                motion: &motion,
                reactive: &reactive,
                result: &result,
                moving: false,
                reprojection: glam::Mat4::IDENTITY.to_cols_array(),
                jitter: [0.; 2],
                near: crate::view::NEAR,
                far: crate::view::FAR,
                fovy: 1.,
                delta_ms: 16.,
                sharpness: 0.5,
                reset,
            };
            self.record(&mut encoder, &inputs)?;
        }
        queue.submit([encoder.finish()]);
        Ok(())
    }
}

impl Scratch {
    fn new(device: &Device, render: [u32; 2]) -> Self {
        let image = |format| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
            texture(device, "upscale scratch", render, output, usage)
        };
        Self {
            depth: image(TextureFormat::R32Float),
            motion: image(MOTION),
            dilated: image(MOTION),
            previous: device.create_buffer(&BufferDescriptor {
                label: Some("upscale previous depth"),
                size: u64::from(render[0]) * u64::from(render[1]) * 4,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }
}

impl Upscaler for Shared {
    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.view.resize(queue, render, display);
        self.sizes = [render, display];
        self.scratch = Scratch::new(&self.device, render);
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let [render_size, upscale_size] = self.sizes;
        let own = &self.scratch;
        self.dilate
            .record(&self.device, encoder, i.motion, i.depth, &own.dilated);
        let info = FsrDispatchInfo {
            color: i.color.clone(),
            depth: i.depth.clone(),
            motion_vectors: own.dilated.clone(),
            exposure: i.exposure.cloned(),
            reactive_mask: Some(i.reactive.clone()),
            transparency_and_composition: None,
            dilated_depth: own.depth.clone(),
            dilated_motion_vectors: own.motion.clone(),
            reconstructed_previous_depth: own.previous.clone(),
            output: i.result.clone(),
            jitter_offset: i.jitter,
            // 库按“像素”除以绘制尺寸，但它的累积一步直接读原始贴图、当成画面比例用。
            // 所以贴图里存画面比例，再乘回尺寸抵消那次除法，两处读到的才一致。
            motion_vector_scale: render_size.map(|v| v as f32),
            render_size,
            upscale_size,
            enable_sharpening: i.sharpness > 0.,
            sharpness: i.sharpness.clamp(0., 1.),
            // 低于 1 毫秒会被拒绝。
            frame_time_delta: i.delta_ms.max(1.),
            pre_exposure: 1.,
            reset_history: i.reset,
            camera_near: i.near * UNITS,
            camera_far: i.far * UNITS,
            camera_fov_y: i.fovy,
            view_space_to_meters_factor: 1. / UNITS,
            flags: FsrDispatchFlags::empty(),
        };
        self.context
            .dispatch(&mut self.view, encoder, &info)
            .map_err(|e| e.to_string())?;
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
