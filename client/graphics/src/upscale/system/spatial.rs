//! MetalFX 空域放大器（`MTLFXSpatialScaler`）封装。
//!
//! 当请求的渲染倍率超出 `MTLFXTemporalScaler` 支持区间（如 0.33 → 3.03× > 3.0×），
//! 或设备不支持/拒绝创建时域放大器时，自动退回到空域放大器。
use super::fx::{self, retain_mtl_texture};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2_metal::{MTLCommandBuffer, MTLPixelFormat};
use wgpu::hal::api::Metal;
use wgpu::{Device, Texture};

const CLASS_NAME: &std::ffi::CStr = c"MTLFXSpatialScalerDescriptor";

/// `MTLFXSpatialScalerColorProcessingMode`。
const COLOR_PERCEPTUAL: isize = 0;
const COLOR_HDR: isize = 2;

/// 固定尺寸的 `MTLFXSpatialScaler`。
pub(crate) struct SpatialScaler {
    raw: Retained<NSObject>,
    render: [u32; 2],
}

// SAFETY: `MTLFXSpatialScaler` 无线程亲和要求，仅由 `&mut System` 单线程访问。
unsafe impl Send for SpatialScaler {}

impl SpatialScaler {
    /// 设备是否支持 `MTLFXSpatialScaler`。
    pub(crate) fn available(device: &Device) -> bool {
        fx::supports_device(CLASS_NAME, device)
    }

    /// 创建指定尺寸的空域放大器；`linear` 为真时使用 HDR 线性模式，否则使用感知（sRGB）模式。
    pub(crate) fn new(
        device: &Device,
        render: [u32; 2],
        display: [u32; 2],
        linear: bool,
    ) -> Result<Self, String> {
        if render[0] == 0 || render[1] == 0 || display[0] == 0 || display[1] == 0 {
            return Err("无效的空域超分尺寸".into());
        }
        let cls = fx::class(CLASS_NAME).ok_or("找不到系统自带的空域超分")?;
        let mode = if linear { COLOR_HDR } else { COLOR_PERCEPTUAL };
        // SAFETY: 选择子与 `MTLFXSpatialScaler.h` 一致。
        unsafe {
            let hal = device.as_hal::<Metal>().ok_or("不是 Metal 设备")?;
            let d: Retained<NSObject> = msg_send![cls, new];
            let _: () = msg_send![&d, setColorTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&d, setOutputTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&d, setInputWidth: render[0] as usize];
            let _: () = msg_send![&d, setInputHeight: render[1] as usize];
            let _: () = msg_send![&d, setOutputWidth: display[0] as usize];
            let _: () = msg_send![&d, setOutputHeight: display[1] as usize];
            let _: () = msg_send![&d, setColorProcessingMode: mode];
            let raw: Option<Retained<NSObject>> =
                msg_send![&d, newSpatialScalerWithDevice: &**hal.raw_device()];
            let raw = raw.ok_or("系统自带的空域超分不接受这个渲染比例")?;
            Ok(Self { raw, render })
        }
    }

    /// 将输入颜色贴图与输出贴图绑定到空域放大器（在进入 `as_hal_mut` 之前调用）。
    ///
    /// # Safety
    /// `color` 和 `output` 的尺寸与格式须与创建时一致。
    pub(crate) unsafe fn bind(&self, color: &Texture, output: &NSObject) -> Result<(), String> {
        let src = retain_mtl_texture(color)?;
        let raw = &self.raw;
        let _: () = msg_send![raw, setColorTexture: Some(&*src)];
        let _: () = msg_send![raw, setOutputTexture: Some(output)];
        let _: () = msg_send![raw, setInputContentWidth: self.render[0] as usize];
        let _: () = msg_send![raw, setInputContentHeight: self.render[1] as usize];
        Ok(())
    }

    /// 将已绑定的空域放大任务编码到 `cmd_buf`。
    ///
    /// # Safety
    /// 调用前必须先调用 [`Self::bind`]；`cmd_buf` 无进行中的编码器。
    pub(crate) unsafe fn encode(&self, cmd_buf: &ProtocolObject<dyn MTLCommandBuffer>) {
        let _: () = msg_send![&self.raw, encodeToCommandBuffer: cmd_buf];
    }
}
