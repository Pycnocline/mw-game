//! macOS 自带的时域放大。
//!
//! 框架从 macOS 13 起才有，所以运行时载入，不在链接时依赖，旧系统仍能启动游戏。
//! 它直接往 Metal 命令缓冲里写，而 `wgpu` 的编码器不能和底层调用混用，
//! 因此每帧单开一个编码器，由调用方插在运动信息之后提交。
use super::{Inputs, Upscaler};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{msg_send, sel};
use objc2_foundation::{NSBundle, NSString};
use objc2_metal::{MTLPixelFormat, MTLTexture};
use wgpu::hal::api::Metal;
use wgpu::*;

const FRAMEWORK: &str = "/System/Library/Frameworks/MetalFX.framework";

pub struct System {
    device: Device,
    scaler: Result<Scaler, String>,
}

/// 固定绘制尺寸和窗口尺寸的放大器。
struct Scaler {
    raw: Retained<NSObject>,
    render: [u32; 2],
    /// 系统是否支持反应遮罩（macOS 14.4 起）。
    reactive: bool,
}

// SAFETY: 放大器没有线程归属要求，只要不同时使用。它只经 `&mut System` 访问，
// 从编译线程移交给渲染线程后，编译线程不再持有。
unsafe impl Send for Scaler {}

impl System {
    /// 设备缺什么；`None` 表示可用。
    pub fn missing(device: &Device) -> Option<&'static str> {
        let Some(class) = descriptor_class() else {
            return Some("系统自带的超分需要 macOS 13 或更高版本");
        };
        // SAFETY: 只借用底层设备问一句，不保存也不销毁。
        let supported = unsafe {
            device.as_hal::<Metal>().is_some_and(|d| {
                let yes: bool = msg_send![class, supportsDevice: &**d.raw_device()];
                yes
            })
        };
        (!supported).then_some("这块显卡不支持系统自带的超分")
    }

    /// 先建一个小的，确认系统肯给。
    pub fn new(device: &Device) -> Result<Self, String> {
        let trial = Scaler::new(device, [256; 2], [512; 2])?;
        Ok(Self {
            device: device.clone(),
            scaler: Ok(trial),
        })
    }
}

fn descriptor_class() -> Option<&'static AnyClass> {
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(FRAMEWORK))?;
    // SAFETY: 载入的是系统框架，没有自定义的初始化代码。
    if !unsafe { bundle.load() } {
        return None;
    }
    AnyClass::get(c"MTLFXTemporalScalerDescriptor")
}

impl Scaler {
    fn new(device: &Device, render: [u32; 2], display: [u32; 2]) -> Result<Self, String> {
        let class = descriptor_class().ok_or("找不到系统自带的超分")?;
        // SAFETY: 选择子和参数类型与系统头文件一致；较新的选择子先问过再用。
        unsafe {
            let device = device.as_hal::<Metal>().ok_or("不是 Metal 设备")?;
            let d: Retained<NSObject> = msg_send![class, new];
            let _: () = msg_send![&d, setColorTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&d, setDepthTextureFormat: MTLPixelFormat::Depth32Float];
            let _: () = msg_send![&d, setMotionTextureFormat: MTLPixelFormat::RG16Float];
            let _: () = msg_send![&d, setOutputTextureFormat: MTLPixelFormat::RGBA16Float];
            let _: () = msg_send![&d, setInputWidth: render[0] as usize];
            let _: () = msg_send![&d, setInputHeight: render[1] as usize];
            let _: () = msg_send![&d, setOutputWidth: display[0] as usize];
            let _: () = msg_send![&d, setOutputHeight: display[1] as usize];
            let reactive = d.respondsToSelector(sel!(setReactiveMaskTextureEnabled:));
            if reactive {
                let _: () = msg_send![&d, setReactiveMaskTextureEnabled: true];
                let _: () = msg_send![&d, setReactiveMaskTextureFormat: MTLPixelFormat::R8Unorm];
            }
            let raw: Option<Retained<NSObject>> =
                msg_send![&d, newTemporalScalerWithDevice: &**device.raw_device()];
            let raw = raw.ok_or("系统自带的超分不接受这个渲染比例")?;
            // 贴图存的是画面比例，乘绘制尺寸得到像素；方向与系统约定相同，指向上一帧。
            let _: () = msg_send![&raw, setMotionVectorScaleX: render[0] as f32];
            let _: () = msg_send![&raw, setMotionVectorScaleY: render[1] as f32];
            let _: () = msg_send![&raw, setDepthReversed: false];
            Ok(Self {
                raw,
                render,
                reactive,
            })
        }
    }

    /// # Safety
    /// 贴图的格式、尺寸须与创建时一致；`encoder` 里没有别的命令。
    unsafe fn encode(&self, encoder: &mut CommandEncoder, i: &Inputs<'_>) -> Result<(), String> {
        let gone = || "拿不到底层贴图".to_string();
        let color = i.color.as_hal::<Metal>().ok_or_else(gone)?;
        let depth = i.depth.as_hal::<Metal>().ok_or_else(gone)?;
        let motion = i.motion.as_hal::<Metal>().ok_or_else(gone)?;
        let reactive = i.reactive.as_hal::<Metal>().ok_or_else(gone)?;
        let result = i.result.as_hal::<Metal>().ok_or_else(gone)?;
        type Raw = ProtocolObject<dyn MTLTexture>;
        let raw = &self.raw;
        let _: () = msg_send![raw, setColorTexture: Some::<&Raw>(color.raw_handle())];
        let _: () = msg_send![raw, setDepthTexture: Some::<&Raw>(depth.raw_handle())];
        let _: () = msg_send![raw, setMotionTexture: Some::<&Raw>(motion.raw_handle())];
        let _: () = msg_send![raw, setOutputTexture: Some::<&Raw>(result.raw_handle())];
        if self.reactive {
            let _: () = msg_send![raw, setReactiveMaskTexture: Some::<&Raw>(reactive.raw_handle())];
        }
        // 不给曝光时系统按 1 处理。
        let exposure = i.exposure.map(|t| t.as_hal::<Metal>().ok_or_else(gone));
        let exposure = exposure.transpose()?;
        let handle = exposure.as_ref().map(|t| {
            let raw: &Raw = t.raw_handle();
            raw
        });
        let _: () = msg_send![raw, setExposureTexture: handle];
        let _: () = msg_send![raw, setInputContentWidth: self.render[0] as usize];
        let _: () = msg_send![raw, setInputContentHeight: self.render[1] as usize];
        let _: () = msg_send![raw, setJitterOffsetX: i.jitter[0]];
        let _: () = msg_send![raw, setJitterOffsetY: i.jitter[1]];
        let _: () = msg_send![raw, setReset: i.reset];
        encoder.as_hal_mut::<Metal, _, _>(|e| {
            let commands = e
                .and_then(|e| e.raw_command_buffer())
                .ok_or("拿不到底层命令缓冲")?;
            let _: () = msg_send![raw, encodeToCommandBuffer: commands];
            Ok(())
        })
    }
}

impl Upscaler for System {
    fn resize(&mut self, _: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.scaler = Scaler::new(&self.device, render, display);
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let scaler = self.scaler.as_ref().map_err(Clone::clone)?;
        // `wgpu` 看不到底层的写入。先用它清一遍，否则它会在第一次读取前把结果清成黑色。
        let view = i.result.create_view(&Default::default());
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("upscale result"),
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
        let mut own = self.device.create_command_encoder(&Default::default());
        // SAFETY: `Targets` 按 `resize` 收到的尺寸和固定格式建贴图；`own` 刚建好，是空的。
        unsafe { scaler.encode(&mut own, i)? };
        Ok(Some(own.finish()))
    }
}
