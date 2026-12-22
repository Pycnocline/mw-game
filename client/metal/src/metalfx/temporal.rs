//! 原生 `MTLFXTemporalScaler` 封装（单命令缓冲直编，支持反应遮罩与倍率范围校验）。
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{msg_send, sel};
use objc2_metal::{MTLCommandBuffer, MTLDevice, MTLPixelFormat, MTLTexture};

use crate::metalfx::load_class;

/// 传入 `MTLFXTemporalScaler` 的单帧原生 Metal 纹理与相机参数。
pub(crate) struct TemporalInputs<'a> {
    pub(crate) color: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) depth: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) motion: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) reactive: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) output: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) jitter: [f32; 2],
    pub(crate) reset: bool,
}

/// 固定输入/输出尺寸的原生 `MTLFXTemporalScaler`。
pub(crate) struct NativeTemporalScaler {
    raw: Retained<NSObject>,
    render_size: [u32; 2],
    reactive_enabled: bool,
}

impl NativeTemporalScaler {
    /// 查询设备是否支持 `MTLFXTemporalScaler`。
    pub(crate) fn is_supported(device: &ProtocolObject<dyn MTLDevice>) -> bool {
        let Some(cls) = load_class(c"MTLFXTemporalScalerDescriptor") else {
            return false;
        };
        // SAFETY: 类方法 `+supportsDevice:` 接受 `id<MTLDevice>` 并返回 `BOOL`。
        unsafe { msg_send![cls, supportsDevice: device] }
    }

    /// 创建指定输入/输出分辨率的原生时域超分器，并在创建前校验设备支持的缩放倍率范围。
    pub(crate) fn new(
        device: &ProtocolObject<dyn MTLDevice>,
        render_size: [u32; 2],
        output_size: [u32; 2],
    ) -> Result<Self, String> {
        let cls = load_class(c"MTLFXTemporalScalerDescriptor")
            .ok_or_else(|| "找不到 MTLFXTemporalScalerDescriptor".to_string())?;
        // SAFETY: 选择子与签名对齐 Apple MetalFX SDK 头文件。
        unsafe {
            let supported: bool = msg_send![cls, supportsDevice: device];
            if !supported {
                return Err("当前 Metal 设备不支持 MTLFXTemporalScaler".into());
            }
            let has_min: bool =
                msg_send![cls, respondsToSelector: sel!(supportedInputContentMinScaleForDevice:)];
            let has_max: bool =
                msg_send![cls, respondsToSelector: sel!(supportedInputContentMaxScaleForDevice:)];
            let min_scale = if has_min {
                let v: f32 = msg_send![cls, supportedInputContentMinScaleForDevice: device];
                if v.is_finite() && v > 0.0 {
                    v
                } else {
                    1.0
                }
            } else {
                1.0
            };
            let max_scale = if has_max {
                let v: f32 = msg_send![cls, supportedInputContentMaxScaleForDevice: device];
                if v.is_finite() && v >= min_scale {
                    v
                } else {
                    3.0
                }
            } else {
                3.0
            };
            let ratio_x = output_size[0] as f32 / render_size[0].max(1) as f32;
            let ratio_y = output_size[1] as f32 / render_size[1].max(1) as f32;
            if ratio_x < min_scale
                || ratio_x > max_scale
                || ratio_y < min_scale
                || ratio_y > max_scale
            {
                return Err(format!(
                    "缩放倍率 ({ratio_x:.2}x, {ratio_y:.2}x) 超出设备支持的 [{min_scale:.2}..={max_scale:.2}]"
                ));
            }

            let desc: Retained<NSObject> = msg_send![cls, new];
            let _: () = msg_send![&desc, setColorTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&desc, setDepthTextureFormat: MTLPixelFormat::Depth32Float];
            let _: () = msg_send![&desc, setMotionTextureFormat: MTLPixelFormat::RG16Float];
            let _: () = msg_send![&desc, setOutputTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&desc, setInputWidth: render_size[0] as usize];
            let _: () = msg_send![&desc, setInputHeight: render_size[1] as usize];
            let _: () = msg_send![&desc, setOutputWidth: output_size[0] as usize];
            let _: () = msg_send![&desc, setOutputHeight: output_size[1] as usize];
            let _: () = msg_send![&desc, setAutoExposureEnabled: true];

            let reactive_enabled = desc.respondsToSelector(sel!(setReactiveMaskTextureEnabled:));
            if reactive_enabled {
                let _: () = msg_send![&desc, setReactiveMaskTextureEnabled: true];
                let _: () = msg_send![&desc, setReactiveMaskTextureFormat: MTLPixelFormat::R8Unorm];
            }

            let raw: Option<Retained<NSObject>> =
                msg_send![&desc, newTemporalScalerWithDevice: device];
            let raw = raw.ok_or_else(|| "创建 MTLFXTemporalScaler 失败".to_string())?;
            let _: () = msg_send![&raw, setMotionVectorScaleX: render_size[0] as f32];
            let _: () = msg_send![&raw, setMotionVectorScaleY: render_size[1] as f32];
            let _: () = msg_send![&raw, setDepthReversed: false];

            Ok(Self {
                raw,
                render_size,
                reactive_enabled,
            })
        }
    }

    /// 直接把时域超分编码进当前帧的 `MTLCommandBuffer`。
    pub(crate) fn encode(
        &self,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        inputs: &TemporalInputs<'_>,
    ) {
        type RawTex = ProtocolObject<dyn MTLTexture>;
        // SAFETY: 所有纹理与命令缓冲归属同一设备，格式和尺寸与创建时完全匹配。
        unsafe {
            let raw = &self.raw;
            let _: () = msg_send![raw, setColorTexture: Some::<&RawTex>(inputs.color)];
            let _: () = msg_send![raw, setDepthTexture: Some::<&RawTex>(inputs.depth)];
            let _: () = msg_send![raw, setMotionTexture: Some::<&RawTex>(inputs.motion)];
            let _: () = msg_send![raw, setOutputTexture: Some::<&RawTex>(inputs.output)];
            if self.reactive_enabled {
                let _: () =
                    msg_send![raw, setReactiveMaskTexture: Some::<&RawTex>(inputs.reactive)];
            }
            let _: () = msg_send![raw, setInputContentWidth: self.render_size[0] as usize];
            let _: () = msg_send![raw, setInputContentHeight: self.render_size[1] as usize];
            let _: () = msg_send![raw, setJitterOffsetX: inputs.jitter[0]];
            let _: () = msg_send![raw, setJitterOffsetY: inputs.jitter[1]];
            let _: () = msg_send![raw, setReset: inputs.reset];
            let _: () = msg_send![raw, encodeToCommandBuffer: cmd];
        }
    }
}
