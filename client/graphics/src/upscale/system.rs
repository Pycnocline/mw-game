//! macOS 自带的超分（MetalFX 时域放大 + 空域回退 + 后处理锐化）。
//!
//! 框架从 macOS 13 起才有，全部通过 `NSBundle` 运行时载入，不在链接时依赖。
//! MetalFX 直接往底层 `MTLCommandBuffer` 编码，因此每帧单开一个编码器返回给调用方排在运动通道之后提交；
//! 目标贴图只在新建或尺寸变化后用 `wgpu` 清零一次标记初始化，后续帧零冗余清屏。
use super::{Inputs, Upscaler};
use wgpu::hal::api::Metal;
use wgpu::*;

pub(crate) mod fx;
mod sharpen;
pub(crate) mod spatial;
mod temporal;

use sharpen::Sharpen;
use spatial::SpatialScaler;
use temporal::{valid_exposure, TemporalScaler};

/// 当前激活的 MetalFX 放大器：优先时域，超出设备倍率上限或受限时自动切空域。
enum Active {
    Temporal(TemporalScaler),
    Spatial(SpatialScaler),
}

pub struct System {
    device: Device,
    linear: bool,
    render: [u32; 2],
    display: [u32; 2],
    active: Result<Active, String>,
    sharpen: Option<Sharpen>,
    /// 已用 `wgpu` 标记过初始化的输出贴图；仅在贴图更换或尺寸变化时清一次。
    initialized: Option<Texture>,
}

impl System {
    /// 设备缺什么；`None` 表示可用。
    pub fn missing(device: &Device) -> Option<&'static str> {
        if !fx::load_framework() {
            return Some("系统自带的超分需要 macOS 13 或更高版本");
        }
        if TemporalScaler::available(device) || SpatialScaler::available(device) {
            None
        } else {
            Some("这块显卡不支持系统自带的超分")
        }
    }

    /// 试建一个小放大器确认设备接受；`linear` 表示输入是线性 HDR 亮度。
    pub fn new(device: &Device, linear: bool) -> Result<Self, String> {
        let render = [256, 256];
        let display = [512, 512];
        let active = build_active(device, render, display, linear, false)?;
        let sharpen = Sharpen::new(device).ok();
        Ok(Self {
            device: device.clone(),
            linear,
            render,
            display,
            active: Ok(active),
            sharpen,
            initialized: None,
        })
    }

    /// 查询设备时域放大支持的倍率上下限 `(min, max)`。
    #[cfg(test)]
    pub(crate) fn supported_scale_range(device: &Device) -> (f32, f32) {
        TemporalScaler::scale_range(device)
    }

    /// 当前是否处于空域回退模式。
    #[cfg(test)]
    pub(crate) fn is_spatial(&self) -> bool {
        matches!(self.active, Ok(Active::Spatial(_)))
    }

    /// 显式构建空域放大实例，供测试与回退验证使用。
    #[cfg(test)]
    pub(crate) fn new_spatial(
        device: &Device,
        render: [u32; 2],
        display: [u32; 2],
        linear: bool,
    ) -> Result<Self, String> {
        let scaler = SpatialScaler::new(device, render, display, linear)?;
        let sharpen = Sharpen::new(device).ok();
        Ok(Self {
            device: device.clone(),
            linear,
            render,
            display,
            active: Ok(Active::Spatial(scaler)),
            sharpen,
            initialized: None,
        })
    }

    /// `wgpu` 看不到底层 MetalFX 的写入；只在每张新输出贴图首次使用时清一次，
    /// 之后 `TextureInitTracker` 已标记为已初始化，不再重复全屏清屏。
    fn ensure_initialized(&mut self, encoder: &mut CommandEncoder, target: &Texture) {
        if self.initialized.as_ref() == Some(target) {
            return;
        }
        let view = target.create_view(&Default::default());
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("upscale result init"),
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
        self.initialized = Some(target.clone());
    }

    /// 线性 HDR 且未提供有效 `1×1 R16Float` 曝光贴图时，切换到 `autoExposureEnabled = true`。
    fn sync_auto_exposure(&mut self, i: &Inputs<'_>) {
        let want_auto = self.linear && valid_exposure(i.exposure).is_none();
        let needs_rebuild = matches!(
            &self.active,
            Ok(Active::Temporal(t)) if t.auto_exposure() != want_auto
        );
        if needs_rebuild {
            self.active = build_active(
                &self.device,
                self.render,
                self.display,
                self.linear,
                want_auto,
            );
        }
    }
}

fn build_active(
    device: &Device,
    render: [u32; 2],
    display: [u32; 2],
    linear: bool,
    auto_exposure: bool,
) -> Result<Active, String> {
    if TemporalScaler::supports_sizes(device, render, display) {
        if let Ok(t) = TemporalScaler::new(device, render, display, auto_exposure) {
            return Ok(Active::Temporal(t));
        }
    }
    let s = SpatialScaler::new(device, render, display, linear)?;
    Ok(Active::Spatial(s))
}

impl Upscaler for System {
    fn resize(&mut self, _: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.render = render;
        self.display = display;
        self.initialized = None;
        if let Some(sharpen) = &mut self.sharpen {
            sharpen.clear_scratch();
        }
        self.active = build_active(&self.device, render, display, self.linear, false);
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        self.sync_auto_exposure(i);
        if let Err(why) = &self.active {
            return Err(why.clone());
        }
        self.ensure_initialized(encoder, i.result);
        let amount = i.sharpness.clamp(0.0, 1.0);
        let use_sharpen = amount > 0.0 && self.sharpen.is_some();
        let result_mtl = fx::retain_mtl_texture(i.result)?;
        let display = self.display;
        let device = self.device.clone();
        if use_sharpen {
            if let Some(sharpen) = &mut self.sharpen {
                let _ = sharpen.scratch(&device, display)?;
            }
        }
        let active = self.active.as_ref().map_err(Clone::clone)?;
        let sharpen = self.sharpen.as_ref();
        // SAFETY: 所有 `wgpu::Texture` 与 `Device` 的 `as_hal` 均在独立作用域内完成并释放锁；
        // 进入 `own.as_hal_mut` 后不再触碰任何 `wgpu` 锁。
        unsafe {
            let target: &objc2::runtime::NSObject = if use_sharpen {
                sharpen
                    .and_then(|s| s.current_scratch())
                    .ok_or("锐化中间贴图未就绪")?
            } else {
                &result_mtl
            };
            match active {
                Active::Temporal(t) => t.bind(i, target)?,
                Active::Spatial(s) => s.bind(i.color, target)?,
            }
            let mut own = device.create_command_encoder(&Default::default());
            own.as_hal_mut::<Metal, _, _>(|e| {
                let cmd_buf = e
                    .and_then(|e| e.raw_command_buffer())
                    .ok_or("拿不到底层命令缓冲")?;
                match active {
                    Active::Temporal(t) => t.encode(cmd_buf),
                    Active::Spatial(s) => s.encode(cmd_buf),
                }
                if use_sharpen {
                    let sharpen = sharpen.ok_or("锐化管线未就绪")?;
                    sharpen.encode(cmd_buf, target, &result_mtl, display, amount)?;
                }
                Ok::<(), String>(())
            })?;
            Ok(Some(own.finish()))
        }
    }
}

#[cfg(test)]
mod tests;
