//! MetalFX 时域放大器（`MTLFXTemporalScaler`）封装。
//!
//! - 启动时查询设备支持的缩放倍率范围（`supportedInputContentMin/MaxScaleForDevice:`）。
//! - 支持线性 HDR（外传 `1×1 R16Float` 曝光贴图，或在未提供曝光时开启 `autoExposureEnabled`）。
//! - 支持反应遮罩（macOS 14.4+），深度固定 `depthReversed = false`（近处为 0）。
//! - 每张 `wgpu::Texture` 单独作用域调用 `as_hal::<Metal>()`，避免触发 `SnatchLock` 递归锁 panic。
use super::fx::{self, retain_mtl_texture};
use crate::upscale::Inputs;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{msg_send, sel};
use objc2_metal::{MTLCommandBuffer, MTLPixelFormat};
use wgpu::hal::api::Metal;
use wgpu::{Device, Texture, TextureFormat};

const CLASS_NAME: &std::ffi::CStr = c"MTLFXTemporalScalerDescriptor";

/// 固定尺寸和曝光模式的 `MTLFXTemporalScaler`。
pub(crate) struct TemporalScaler {
    raw: Retained<NSObject>,
    render: [u32; 2],
    reactive: bool,
    auto_exposure: bool,
}

// SAFETY: `MTLFXTemporalScaler` 没有线程亲和要求，且全程仅通过 `&mut System` 单线程访问。
unsafe impl Send for TemporalScaler {}

impl TemporalScaler {
    /// 设备是否支持 `MTLFXTemporalScaler`。
    pub(crate) fn available(device: &Device) -> bool {
        fx::supports_device(CLASS_NAME, device)
    }

    /// 查询设备支持的时域放大倍率上下限 `(min_scale, max_scale)`（`display / render`）。
    pub(crate) fn scale_range(device: &Device) -> (f32, f32) {
        let Some(cls) = fx::class(CLASS_NAME) else {
            return (1.0, 3.0);
        };
        // SAFETY: 类方法查询先用 `respondsToSelector:` 确认（macOS 14+ 提供）。
        unsafe {
            let Some(hal) = device.as_hal::<Metal>() else {
                return (1.0, 3.0);
            };
            let raw = &**hal.raw_device();
            let has_min: bool =
                msg_send![cls, respondsToSelector: sel!(supportedInputContentMinScaleForDevice:)];
            let has_max: bool =
                msg_send![cls, respondsToSelector: sel!(supportedInputContentMaxScaleForDevice:)];
            let min = if has_min {
                let v: f32 = msg_send![cls, supportedInputContentMinScaleForDevice: raw];
                if v.is_finite() && v > 0.0 {
                    v
                } else {
                    1.0
                }
            } else {
                1.0
            };
            let max = if has_max {
                let v: f32 = msg_send![cls, supportedInputContentMaxScaleForDevice: raw];
                if v.is_finite() && v >= min {
                    v
                } else {
                    3.0
                }
            } else {
                3.0
            };
            (min, max)
        }
    }

    /// 判断 `render -> display` 的长宽倍率是否落在设备时域放大支持区间内。
    pub(crate) fn supports_sizes(device: &Device, render: [u32; 2], display: [u32; 2]) -> bool {
        if render[0] == 0 || render[1] == 0 || display[0] == 0 || display[1] == 0 {
            return false;
        }
        let (min, max) = Self::scale_range(device);
        let sx = display[0] as f32 / render[0] as f32;
        let sy = display[1] as f32 / render[1] as f32;
        (min..=max).contains(&sx) && (min..=max).contains(&sy)
    }

    /// 按固定输入/输出尺寸和自动曝光开关创建 `MTLFXTemporalScaler`。
    pub(crate) fn new(
        device: &Device,
        render: [u32; 2],
        display: [u32; 2],
        auto_exposure: bool,
    ) -> Result<Self, String> {
        if !Self::supports_sizes(device, render, display) {
            return Err("渲染比例超出系统时域超分的支持范围".into());
        }
        let cls = fx::class(CLASS_NAME).ok_or("找不到系统自带的时域超分")?;
        // SAFETY: 选择子与参数类型与 `MTLFXTemporalScaler.h` 一致，较新选择子先查询再调用。
        unsafe {
            let hal = device.as_hal::<Metal>().ok_or("不是 Metal 设备")?;
            let d: Retained<NSObject> = msg_send![cls, new];
            let _: () = msg_send![&d, setColorTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&d, setDepthTextureFormat: MTLPixelFormat::Depth32Float];
            let _: () = msg_send![&d, setMotionTextureFormat: MTLPixelFormat::RG16Float];
            let _: () = msg_send![&d, setOutputTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&d, setInputWidth: render[0] as usize];
            let _: () = msg_send![&d, setInputHeight: render[1] as usize];
            let _: () = msg_send![&d, setOutputWidth: display[0] as usize];
            let _: () = msg_send![&d, setOutputHeight: display[1] as usize];
            let _: () = msg_send![&d, setAutoExposureEnabled: auto_exposure];
            let reactive = d.respondsToSelector(sel!(setReactiveMaskTextureEnabled:));
            if reactive {
                let _: () = msg_send![&d, setReactiveMaskTextureEnabled: true];
                let _: () = msg_send![&d, setReactiveMaskTextureFormat: MTLPixelFormat::R8Unorm];
            }
            let raw: Option<Retained<NSObject>> =
                msg_send![&d, newTemporalScalerWithDevice: &**hal.raw_device()];
            let raw = raw.ok_or("系统自带的时域超分不接受这个渲染比例")?;
            // 运动贴图存的是画面比例，乘以绘制尺寸换算成像素，方向与 MetalFX 约定一致（指向上一帧）。
            let _: () = msg_send![&raw, setMotionVectorScaleX: render[0] as f32];
            let _: () = msg_send![&raw, setMotionVectorScaleY: render[1] as f32];
            let _: () = msg_send![&raw, setDepthReversed: false];
            Ok(Self {
                raw,
                render,
                reactive,
                auto_exposure,
            })
        }
    }

    pub(crate) fn auto_exposure(&self) -> bool {
        self.auto_exposure
    }

    /// 将所有输入输出贴图按独立作用域绑定到放大器（在进入 `as_hal_mut` 之前调用，避免嵌套持锁）。
    ///
    /// # Safety
    /// 所有输入与输出贴图的尺寸和像素格式必须与创建时一致。
    pub(crate) unsafe fn bind(&self, i: &Inputs<'_>, output: &NSObject) -> Result<(), String> {
        let color = retain_mtl_texture(i.color)?;
        let depth = retain_mtl_texture(i.depth)?;
        let motion = retain_mtl_texture(i.motion)?;
        let reactive = self
            .reactive
            .then(|| retain_mtl_texture(i.reactive))
            .transpose()?;
        let exposure = valid_exposure(i.exposure)
            .map(retain_mtl_texture)
            .transpose()?;
        let raw = &self.raw;
        let _: () = msg_send![raw, setColorTexture: Some(&*color)];
        let _: () = msg_send![raw, setDepthTexture: Some(&*depth)];
        let _: () = msg_send![raw, setMotionTexture: Some(&*motion)];
        let _: () = msg_send![raw, setOutputTexture: Some(output)];
        if let Some(mask) = reactive.as_deref() {
            let _: () = msg_send![raw, setReactiveMaskTexture: Some(mask)];
        }
        let _: () = msg_send![raw, setExposureTexture: exposure.as_deref()];
        let _: () = msg_send![raw, setInputContentWidth: self.render[0] as usize];
        let _: () = msg_send![raw, setInputContentHeight: self.render[1] as usize];
        let _: () = msg_send![raw, setJitterOffsetX: i.jitter[0]];
        let _: () = msg_send![raw, setJitterOffsetY: i.jitter[1]];
        let _: () = msg_send![raw, setReset: i.reset];
        Ok(())
    }

    /// 将已绑定的放大任务编码到 `cmd_buf`。
    ///
    /// # Safety
    /// 调用前必须先调用 [`Self::bind`]；`cmd_buf` 无进行中的编码器。
    pub(crate) unsafe fn encode(&self, cmd_buf: &ProtocolObject<dyn MTLCommandBuffer>) {
        let _: () = msg_send![&self.raw, encodeToCommandBuffer: cmd_buf];
    }
}

/// MetalFX 仅接受 `1×1 R16Float` 曝光贴图；不满足时返回 `None` 交由自动曝光或默认 1.0 处理。
pub(crate) fn valid_exposure(tex: Option<&Texture>) -> Option<&Texture> {
    tex.filter(|t| t.format() == TextureFormat::R16Float && t.width() == 1 && t.height() == 1)
}
