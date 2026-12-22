//! 原生 `CAMetalLayer` 窗口表面与离屏渲染目标。
mod readback;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSSize;
use objc2_metal::{
    MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use raw_window_metal::Layer;

pub(crate) use self::readback::{readback_rgba, write_png};

/// 输出表面的像素格式（与 macOS `CAMetalLayer` 原生首选格式一致）。
pub(crate) const OUTPUT_FORMAT: MTLPixelFormat = MTLPixelFormat::BGRA8Unorm;

/// 渲染器的呈现表面：原生 `CAMetalLayer` 窗口或离屏 `MTLTexture`。
pub(crate) enum Surface {
    /// 窗口表面，通过 `raw-window-metal` 附着在 `NSView` 子层上。
    Window {
        layer: Retained<CAMetalLayer>,
        size: [u32; 2],
        vsync: bool,
    },
    /// 离屏纹理表面，用于截图、回放与无窗口 GPU 测试。
    Offscreen {
        texture: Retained<ProtocolObject<dyn MTLTexture>>,
        size: [u32; 2],
    },
}

/// 单帧获取到的目标纹理及可选窗口可呈现对象。
pub(crate) struct AcquiredTarget {
    pub(crate) texture: Retained<ProtocolObject<dyn MTLTexture>>,
    pub(crate) drawable: Option<Retained<ProtocolObject<dyn CAMetalDrawable>>>,
}

impl Surface {
    /// 从实现了 `HasWindowHandle` 的 macOS 窗口句柄创建原生 `CAMetalLayer`。
    pub(crate) fn window<W: HasWindowHandle>(
        device: &ProtocolObject<dyn MTLDevice>,
        handle: &W,
        size: [u32; 2],
        vsync: bool,
    ) -> Result<Self, String> {
        let size = clamp_size(size);
        let raw_handle = handle
            .window_handle()
            .map_err(|e| format!("获取窗口句柄失败: {e}"))?
            .as_raw();
        let layer_wrap = match raw_handle {
            // SAFETY: 窗口句柄来自有效的 `HasWindowHandle`，在 macOS 上指向 `NSView`。
            RawWindowHandle::AppKit(appkit) => unsafe { Layer::from_ns_view(appkit.ns_view) },
            _ => return Err("原生 Metal 窗口仅支持 AppKit NSView 句柄".into()),
        };
        let raw_ptr: *mut CAMetalLayer = layer_wrap.into_raw().as_ptr().cast();
        // SAFETY: `Layer::into_raw` 移交 +1 引用计数的有效 `CAMetalLayer` 指针。
        let layer = unsafe { Retained::from_raw(raw_ptr) }
            .ok_or_else(|| "创建 CAMetalLayer 失败".to_string())?;
        layer.setDevice(Some(device));
        layer.setPixelFormat(OUTPUT_FORMAT);
        layer.setFramebufferOnly(false);
        layer.setDrawableSize(NSSize::new(size[0] as f64, size[1] as f64));
        layer.setDisplaySyncEnabled(vsync);
        Ok(Self::Window { layer, size, vsync })
    }

    /// 创建离屏 `BGRA8Unorm` 渲染目标纹理。
    pub(crate) fn offscreen(
        device: &ProtocolObject<dyn MTLDevice>,
        size: [u32; 2],
    ) -> Result<Self, String> {
        let size = clamp_size(size);
        let texture = create_offscreen_texture(device, size)?;
        Ok(Self::Offscreen { texture, size })
    }

    /// 返回当前表面像素尺寸。
    pub(crate) fn size(&self) -> [u32; 2] {
        match self {
            Self::Window { size, .. } | Self::Offscreen { size, .. } => *size,
        }
    }

    /// 调整表面尺寸。
    pub(crate) fn resize(&mut self, device: &ProtocolObject<dyn MTLDevice>, size: [u32; 2]) {
        let size = clamp_size(size);
        if self.size() == size {
            return;
        }
        match self {
            Self::Window {
                layer, size: cur, ..
            } => {
                layer.setDrawableSize(NSSize::new(size[0] as f64, size[1] as f64));
                *cur = size;
            }
            Self::Offscreen { texture, size: cur } => {
                if let Ok(next) = create_offscreen_texture(device, size) {
                    *texture = next;
                    *cur = size;
                }
            }
        }
    }

    /// 开关窗口垂直同步（离屏模式忽略）。
    pub(crate) fn set_vsync(&mut self, on: bool) {
        if let Self::Window { layer, vsync, .. } = self {
            layer.setDisplaySyncEnabled(on);
            *vsync = on;
        }
    }

    /// 获取本帧绘制目标纹理。
    pub(crate) fn acquire(&self) -> Result<AcquiredTarget, String> {
        match self {
            Self::Window { layer, .. } => {
                let drawable = layer
                    .nextDrawable()
                    .ok_or_else(|| "CAMetalLayer::nextDrawable 返回空".to_string())?;
                let texture = drawable.texture();
                Ok(AcquiredTarget {
                    texture,
                    drawable: Some(drawable),
                })
            }
            Self::Offscreen { texture, .. } => Ok(AcquiredTarget {
                texture: texture.clone(),
                drawable: None,
            }),
        }
    }
}

fn clamp_size(size: [u32; 2]) -> [u32; 2] {
    [size[0].max(1), size[1].max(1)]
}

fn create_offscreen_texture(
    device: &ProtocolObject<dyn MTLDevice>,
    size: [u32; 2],
) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
    // SAFETY: 尺寸已限制为 >= 1，格式有效。
    let desc = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            OUTPUT_FORMAT,
            size[0] as usize,
            size[1] as usize,
            false,
        )
    };
    desc.setStorageMode(MTLStorageMode::Private);
    desc.setUsage(
        MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead | MTLTextureUsage::ShaderWrite,
    );
    device
        .newTextureWithDescriptor(&desc)
        .ok_or_else(|| "创建离屏 MTLTexture 失败".to_string())
}
