//! 原生 `MTLFXFrameInterpolator` 封装（macOS 26+ 运行时载入，单命令缓冲直编）。
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2_metal::{MTLCommandBuffer, MTLDevice, MTLPixelFormat, MTLTexture};

use crate::metalfx::load_class;

/// 传入 `MTLFXFrameInterpolator` 的单帧纹理和相机元数据。
pub(crate) struct InterpolateInputs<'a> {
    pub(crate) color: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) prev_color: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) depth: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) motion: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) output: &'a ProtocolObject<dyn MTLTexture>,
    pub(crate) delta_time: f32,
    pub(crate) near_plane: f32,
    pub(crate) far_plane: f32,
    pub(crate) fov_deg: f32,
    pub(crate) aspect_ratio: f32,
    pub(crate) jitter: [f32; 2],
    pub(crate) reset: bool,
}

/// 原生 `MTLFXFrameInterpolator`（输入深度/运动为 `render_size`，输入/输出颜色为 `output_size`）。
pub(crate) struct NativeFrameInterpolator {
    raw: Retained<NSObject>,
    output_size: [u32; 2],
}

impl NativeFrameInterpolator {
    /// 查询当前系统（macOS 26+）及 GPU 是否支持 `MTLFXFrameInterpolator`。
    pub(crate) fn is_supported(device: &ProtocolObject<dyn MTLDevice>) -> bool {
        let Some(cls) = load_class(c"MTLFXFrameInterpolatorDescriptor") else {
            return false;
        };
        // SAFETY: `+supportsDevice:` 接受 `id<MTLDevice>` 并返回 `BOOL`。
        unsafe { msg_send![cls, supportsDevice: device] }
    }

    /// 创建指定尺寸的原生帧插值器。
    pub(crate) fn new(
        device: &ProtocolObject<dyn MTLDevice>,
        render_size: [u32; 2],
        output_size: [u32; 2],
    ) -> Result<Self, String> {
        let cls = load_class(c"MTLFXFrameInterpolatorDescriptor").ok_or_else(|| {
            "当前 macOS 不支持 MTLFXFrameInterpolator（需要 macOS 26+）".to_string()
        })?;
        // SAFETY: 属性选择子与类型完全对齐 `MTLFXFrameInterpolator.h`。
        unsafe {
            let supported: bool = msg_send![cls, supportsDevice: device];
            if !supported {
                return Err("当前 Metal 设备不支持 MTLFXFrameInterpolator".into());
            }
            let desc: Retained<NSObject> = msg_send![cls, new];
            let _: () = msg_send![&desc, setColorTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&desc, setOutputTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&desc, setDepthTextureFormat: MTLPixelFormat::Depth32Float];
            let _: () = msg_send![&desc, setMotionTextureFormat: MTLPixelFormat::RG16Float];
            let _: () = msg_send![&desc, setInputWidth: render_size[0] as usize];
            let _: () = msg_send![&desc, setInputHeight: render_size[1] as usize];
            let _: () = msg_send![&desc, setOutputWidth: output_size[0] as usize];
            let _: () = msg_send![&desc, setOutputHeight: output_size[1] as usize];

            let raw: Option<Retained<NSObject>> =
                msg_send![&desc, newFrameInterpolatorWithDevice: device];
            let raw = raw.ok_or_else(|| "创建 MTLFXFrameInterpolator 失败".to_string())?;
            let _: () = msg_send![&raw, setDepthReversed: false];
            let _: () = msg_send![&raw, setIsUITextureComposited: false];

            Ok(Self { raw, output_size })
        }
    }

    /// 在当前帧 `MTLCommandBuffer` 上编码帧插值，生成上一帧与本帧之间的中间帧。
    pub(crate) fn encode(
        &self,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        i: &InterpolateInputs<'_>,
    ) {
        type RawTex = ProtocolObject<dyn MTLTexture>;
        // SAFETY: 纹理格式、用途和尺寸均满足描述符约定。
        unsafe {
            let raw = &self.raw;
            let _: () = msg_send![raw, setColorTexture: Some::<&RawTex>(i.color)];
            let _: () = msg_send![raw, setPrevColorTexture: Some::<&RawTex>(i.prev_color)];
            let _: () = msg_send![raw, setDepthTexture: Some::<&RawTex>(i.depth)];
            let _: () = msg_send![raw, setMotionTexture: Some::<&RawTex>(i.motion)];
            let _: () = msg_send![raw, setOutputTexture: Some::<&RawTex>(i.output)];
            let _: () = msg_send![raw, setMotionVectorScaleX: self.output_size[0] as f32];
            let _: () = msg_send![raw, setMotionVectorScaleY: self.output_size[1] as f32];
            let _: () = msg_send![raw, setDeltaTime: i.delta_time];
            let _: () = msg_send![raw, setNearPlane: i.near_plane];
            let _: () = msg_send![raw, setFarPlane: i.far_plane];
            let _: () = msg_send![raw, setFieldOfView: i.fov_deg];
            let _: () = msg_send![raw, setAspectRatio: i.aspect_ratio];
            let _: () = msg_send![raw, setJitterOffsetX: i.jitter[0]];
            let _: () = msg_send![raw, setJitterOffsetY: i.jitter[1]];
            let _: () = msg_send![raw, setShouldResetHistory: i.reset];
            let _: () = msg_send![raw, encodeToCommandBuffer: cmd];
        }
    }
}
