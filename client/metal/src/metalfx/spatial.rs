//! 原生 `MTLFXSpatialScaler` 封装（单命令缓冲直编，支持 `Perceptual` 与 `Linear` 模式）。
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2_metal::{MTLCommandBuffer, MTLDevice, MTLPixelFormat, MTLTexture};

use crate::metalfx::load_class;

/// `MTLFXSpatialScalerColorProcessingModePerceptual = 0`
const MODE_PERCEPTUAL: isize = 0;
/// `MTLFXSpatialScalerColorProcessingModeLinear = 1`
const MODE_LINEAR: isize = 1;

/// 固定输入/输出尺寸的原生 `MTLFXSpatialScaler`。
pub(crate) struct NativeSpatialScaler {
    raw: Retained<NSObject>,
    render_size: [u32; 2],
}

impl NativeSpatialScaler {
    /// 查询设备是否支持 `MTLFXSpatialScaler`。
    pub(crate) fn is_supported(device: &ProtocolObject<dyn MTLDevice>) -> bool {
        let Some(cls) = load_class(c"MTLFXSpatialScalerDescriptor") else {
            return false;
        };
        // SAFETY: `+supportsDevice:` 接受 `id<MTLDevice>` 并返回 `BOOL`。
        unsafe { msg_send![cls, supportsDevice: device] }
    }

    /// 创建指定输入/输出分辨率的空间超分器。`linear` 为真时使用 `Linear`，否则使用 `Perceptual`。
    pub(crate) fn new(
        device: &ProtocolObject<dyn MTLDevice>,
        render_size: [u32; 2],
        output_size: [u32; 2],
        linear: bool,
    ) -> Result<Self, String> {
        let cls = load_class(c"MTLFXSpatialScalerDescriptor")
            .ok_or_else(|| "找不到 MTLFXSpatialScalerDescriptor".to_string())?;
        // SAFETY: 选择子与参数类型对齐 MetalFX SDK 头文件。
        unsafe {
            let supported: bool = msg_send![cls, supportsDevice: device];
            if !supported {
                return Err("当前 Metal 设备不支持 MTLFXSpatialScaler".into());
            }
            let desc: Retained<NSObject> = msg_send![cls, new];
            let _: () = msg_send![&desc, setColorTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&desc, setOutputTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&desc, setInputWidth: render_size[0] as usize];
            let _: () = msg_send![&desc, setInputHeight: render_size[1] as usize];
            let _: () = msg_send![&desc, setOutputWidth: output_size[0] as usize];
            let _: () = msg_send![&desc, setOutputHeight: output_size[1] as usize];
            let mode = if linear { MODE_LINEAR } else { MODE_PERCEPTUAL };
            let _: () = msg_send![&desc, setColorProcessingMode: mode];

            let raw: Option<Retained<NSObject>> =
                msg_send![&desc, newSpatialScalerWithDevice: device];
            let raw = raw.ok_or_else(|| "创建 MTLFXSpatialScaler 失败".to_string())?;
            Ok(Self { raw, render_size })
        }
    }

    /// 在当前帧 `MTLCommandBuffer` 上编码空间超分。
    pub(crate) fn encode(
        &self,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        color: &ProtocolObject<dyn MTLTexture>,
        output: &ProtocolObject<dyn MTLTexture>,
    ) {
        type RawTex = ProtocolObject<dyn MTLTexture>;
        // SAFETY: 纹理与命令缓冲属于同一设备且尺寸、格式与创建时一致。
        unsafe {
            let raw = &self.raw;
            let _: () = msg_send![raw, setColorTexture: Some::<&RawTex>(color)];
            let _: () = msg_send![raw, setOutputTexture: Some::<&RawTex>(output)];
            let _: () = msg_send![raw, setInputContentWidth: self.render_size[0] as usize];
            let _: () = msg_send![raw, setInputContentHeight: self.render_size[1] as usize];
            let _: () = msg_send![raw, encodeToCommandBuffer: cmd];
        }
    }
}
