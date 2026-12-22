//! macOS 26+ 原生插帧（`MTLFXFrameInterpolator`）。
//!
//! 全部通过 `NSBundle` 运行时载入，无编译期 SDK 依赖；在 macOS < 26 或非 macOS 平台上
//! `available` 返回 `false`、`new` 返回可读错误，不影响全平台编译。
use super::{FrameGenerator, GenerateInputs};
#[cfg(not(target_os = "macos"))]
use wgpu::*;

#[cfg(not(target_os = "macos"))]
/// macOS 26+ MetalFX 插帧器在非 macOS 平台上的占位实现。
pub struct MetalFxInterpolator;

#[cfg(not(target_os = "macos"))]
impl MetalFxInterpolator {
    /// 当前设备是否支持 `MTLFXFrameInterpolator`（非 macOS 恒为 `false`）。
    pub fn available(_device: &Device) -> bool {
        false
    }

    /// 创建插帧器；非 macOS 平台返回错误。
    pub fn new(_device: &Device) -> Result<Self, String> {
        Err("系统自带的插帧仅支持 macOS 26 或更高版本".into())
    }
}

#[cfg(not(target_os = "macos"))]
impl FrameGenerator for MetalFxInterpolator {
    fn record(
        &mut self,
        _: &Device,
        _: &Queue,
        _: &mut CommandEncoder,
        _: &GenerateInputs<'_>,
        _: &TextureView,
    ) -> Result<Option<CommandBuffer>, String> {
        Err("系统自带的插帧仅支持 macOS 26 或更高版本".into())
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{FrameGenerator, GenerateInputs};
    use crate::upscale::system::fx::{
        self, blit_texture, create_private_texture, mtl_pixel_format, mtl_texture_usage,
        retain_mtl_texture, USAGE_RENDER_TARGET, USAGE_SHADER_READ, USAGE_SHADER_WRITE,
    };
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2_metal::MTLPixelFormat;
    use wgpu::hal::api::Metal;
    use wgpu::*;

    const CLASS_NAME: &std::ffi::CStr = c"MTLFXFrameInterpolatorDescriptor";

    #[derive(Clone, Copy, PartialEq, Eq)]
    struct Key {
        render: [u32; 2],
        display: [u32; 2],
        format: TextureFormat,
    }

    struct Instance {
        key: Key,
        raw: Retained<NSObject>,
        prev_color: Retained<NSObject>,
        out_scratch: Option<Retained<NSObject>>,
        output_usage: usize,
        has_prev: bool,
    }

    // SAFETY: `MTLFXFrameInterpolator` 与私有 `MTLTexture` 仅经 `&mut` 单线程访问。
    unsafe impl Send for Instance {}

    /// macOS 26+ `MTLFXFrameInterpolator` 帧插值器。
    pub struct MetalFxInterpolator {
        instance: Option<Instance>,
        /// 已由 `wgpu` 标记过初始化的输出贴图（兼容双槽轮换，避免每帧清屏）。
        initialized: Vec<Texture>,
    }

    impl MetalFxInterpolator {
        /// 查询当前 Metal 设备是否支持 `MTLFXFrameInterpolator`（需 macOS 26+）。
        pub fn available(device: &Device) -> bool {
            fx::supports_device(CLASS_NAME, device)
        }

        /// 创建插帧器；在 macOS < 26 或不支持的设备上返回错误。
        pub fn new(device: &Device) -> Result<Self, String> {
            if !Self::available(device) {
                return Err("系统自带的插帧需要 macOS 26 或更高版本及支持的显卡".into());
            }
            Ok(Self {
                instance: None,
                initialized: Vec::new(),
            })
        }

        fn ensure_initialized(&mut self, encoder: &mut CommandEncoder, target: &Texture) {
            if self.initialized.iter().any(|t| t == target) {
                return;
            }
            let view = target.create_view(&Default::default());
            encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("metalfx framegen init"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view: &view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if self.initialized.len() >= 4 {
                self.initialized.clear();
            }
            self.initialized.push(target.clone());
        }

        fn instance_for(&mut self, device: &Device, key: Key) -> Result<&mut Instance, String> {
            let matches = self.instance.as_ref().is_some_and(|i| i.key == key);
            if !matches {
                self.initialized.clear();
                self.instance = Some(Instance::new(device, key)?);
            }
            Ok(self.instance.as_mut().expect("已创建"))
        }
    }

    impl Instance {
        fn new(device: &Device, key: Key) -> Result<Self, String> {
            let cls = fx::class(CLASS_NAME).ok_or("找不到系统自带的插帧")?;
            let color_fmt = mtl_pixel_format(key.format)?;
            // SAFETY: 选择子与 `MTLFXFrameInterpolator.h` 一致。
            let (raw, color_usage, output_usage) = unsafe {
                let hal = device.as_hal::<Metal>().ok_or("不是 Metal 设备")?;
                let d: Retained<NSObject> = msg_send![cls, new];
                let _: () = msg_send![&d, setColorTextureFormat: color_fmt];
                let _: () = msg_send![&d, setOutputTextureFormat: color_fmt];
                let _: () = msg_send![&d, setDepthTextureFormat: MTLPixelFormat::Depth32Float];
                let _: () = msg_send![&d, setMotionTextureFormat: MTLPixelFormat::RG16Float];
                let _: () = msg_send![&d, setInputWidth: key.render[0] as usize];
                let _: () = msg_send![&d, setInputHeight: key.render[1] as usize];
                let _: () = msg_send![&d, setOutputWidth: key.display[0] as usize];
                let _: () = msg_send![&d, setOutputHeight: key.display[1] as usize];
                let raw: Option<Retained<NSObject>> =
                    msg_send![&d, newFrameInterpolatorWithDevice: &**hal.raw_device()];
                let raw = raw.ok_or("系统自带的插帧不接受当前分辨率或格式")?;
                let color_usage: usize = msg_send![&raw, colorTextureUsage];
                let output_usage: usize = msg_send![&raw, outputTextureUsage];
                (raw, color_usage, output_usage)
            };
            let prev_color = create_private_texture(
                device,
                key.display,
                color_fmt,
                color_usage | USAGE_SHADER_READ | USAGE_RENDER_TARGET,
            )?;
            Ok(Self {
                key,
                raw,
                prev_color,
                out_scratch: None,
                output_usage,
                has_prev: false,
            })
        }

        fn ensure_out_scratch(&mut self, device: &Device) -> Result<&NSObject, String> {
            if self.out_scratch.is_none() {
                let fmt = mtl_pixel_format(self.key.format)?;
                let usage = self.output_usage
                    | USAGE_SHADER_READ
                    | USAGE_SHADER_WRITE
                    | USAGE_RENDER_TARGET;
                let tex = create_private_texture(device, self.key.display, fmt, usage)?;
                self.out_scratch = Some(tex);
            }
            Ok(self.out_scratch.as_deref().expect("已创建"))
        }
    }

    impl FrameGenerator for MetalFxInterpolator {
        fn record(
            &mut self,
            device: &Device,
            _: &Queue,
            encoder: &mut CommandEncoder,
            i: &GenerateInputs<'_>,
            _: &TextureView,
        ) -> Result<Option<CommandBuffer>, String> {
            let key = Key {
                render: i.render,
                display: i.display,
                format: i.format,
            };
            self.ensure_initialized(encoder, i.out_texture);
            let inst = self.instance_for(device, key)?;
            let color = retain_mtl_texture(i.color_texture)?;
            let depth = retain_mtl_texture(i.depth_texture)?;
            let motion = retain_mtl_texture(i.motion_texture)?;
            let out_mtl = retain_mtl_texture(i.out_texture)?;
            let need_blit = (mtl_texture_usage(&out_mtl) & inst.output_usage) != inst.output_usage;
            if need_blit {
                let _ = inst.ensure_out_scratch(device)?;
            }
            let reset = i.reset || !inst.has_prev;
            let prev: &NSObject = if reset { &color } else { &inst.prev_color };
            let target: &NSObject = if need_blit {
                inst.out_scratch.as_deref().ok_or("插帧中间贴图未就绪")?
            } else {
                &out_mtl
            };
            let dt = (i.delta_ms / 1000.0).max(1e-4);
            let fovy_deg = i.fovy.to_degrees().clamp(1.0, 179.0);
            let aspect = if i.aspect.is_finite() && i.aspect > 0.0 {
                i.aspect
            } else {
                i.display[0] as f32 / i.display[1].max(1) as f32
            };
            // SAFETY: 所有底层贴图均已单独作用域保留；`own` 仅用于原生 Metal 编码。
            unsafe {
                let raw = &inst.raw;
                let _: () = msg_send![raw, setColorTexture: Some(&*color)];
                let _: () = msg_send![raw, setPrevColorTexture: Some(prev)];
                let _: () = msg_send![raw, setDepthTexture: Some(&*depth)];
                let _: () = msg_send![raw, setMotionTexture: Some(&*motion)];
                let _: () = msg_send![raw, setOutputTexture: Some(target)];
                // 运动贴图以画面宽高为单位、指向上一帧；乘输出尺寸换算为颜色贴图坐标中的像素位移。
                let _: () = msg_send![raw, setMotionVectorScaleX: i.display[0] as f32];
                let _: () = msg_send![raw, setMotionVectorScaleY: i.display[1] as f32];
                let _: () = msg_send![raw, setDeltaTime: dt];
                let _: () = msg_send![raw, setNearPlane: i.near];
                let _: () = msg_send![raw, setFarPlane: i.far];
                let _: () = msg_send![raw, setFieldOfView: fovy_deg];
                let _: () = msg_send![raw, setAspectRatio: aspect];
                let _: () = msg_send![raw, setJitterOffsetX: i.jitter[0]];
                let _: () = msg_send![raw, setJitterOffsetY: i.jitter[1]];
                let _: () = msg_send![raw, setDepthReversed: false];
                let _: () = msg_send![raw, setShouldResetHistory: reset];
                let mut own = device.create_command_encoder(&Default::default());
                own.as_hal_mut::<Metal, _, _>(|e| {
                    let cmd_buf = e
                        .and_then(|e| e.raw_command_buffer())
                        .ok_or("拿不到底层命令缓冲")?;
                    let _: () = msg_send![raw, encodeToCommandBuffer: cmd_buf];
                    if need_blit {
                        blit_texture(cmd_buf, target, &out_mtl, i.display)?;
                    }
                    blit_texture(cmd_buf, &color, &inst.prev_color, i.display)?;
                    Ok::<(), String>(())
                })?;
                inst.has_prev = true;
                Ok(Some(own.finish()))
            }
        }

        fn reset(&mut self) {
            if let Some(inst) = &mut self.instance {
                inst.has_prev = false;
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::MetalFxInterpolator;
