//! macOS Metal 与 MetalFX 的底层运行时桥接：按需载入框架、安全作用域获取贴图、创建私有贴图与硬件探测。
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObject, ProtocolObject};
use objc2::{msg_send, Encode, Encoding};
use objc2_foundation::{NSBundle, NSString};
use objc2_metal::{MTLPixelFormat, MTLTexture};
use std::ffi::CStr;
use std::sync::OnceLock;
use wgpu::hal::api::Metal;
use wgpu::{Device, Texture, TextureFormat};

const FRAMEWORK: &str = "/System/Library/Frameworks/MetalFX.framework";

/// `MTLTextureUsage` 位标志。
pub(crate) const USAGE_SHADER_READ: usize = 1 << 0;
pub(crate) const USAGE_SHADER_WRITE: usize = 1 << 1;
pub(crate) const USAGE_RENDER_TARGET: usize = 1 << 2;
/// `MTLStorageModePrivate`。
const STORAGE_MODE_PRIVATE: usize = 2;

/// 与 Objective-C `MTLOrigin` / `MTLSize` 二进制和编码一致的三维整数结构。
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct MtlExtent {
    pub x: usize,
    pub y: usize,
    pub z: usize,
}

unsafe impl Encode for MtlExtent {
    const ENCODING: Encoding =
        Encoding::Struct("?", &[usize::ENCODING, usize::ENCODING, usize::ENCODING]);
}

/// 载入系统 `MetalFX.framework`，结果全局缓存。
pub(crate) fn load_framework() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        let Some(bundle) = NSBundle::bundleWithPath(&NSString::from_str(FRAMEWORK)) else {
            return false;
        };
        // SAFETY: 载入系统自带的 MetalFX 框架，无自定义初始化副作用。
        unsafe { bundle.load() }
    })
}

/// 运行时按类名查找 MetalFX 描述符类；旧系统找不到时返回 `None`。
pub(crate) fn class(name: &CStr) -> Option<&'static AnyClass> {
    if !load_framework() {
        return None;
    }
    AnyClass::get(name)
}

/// 询问某个 MetalFX 描述符类是否支持当前设备。
pub(crate) fn supports_device(class_name: &CStr, device: &Device) -> bool {
    let Some(cls) = class(class_name) else {
        return false;
    };
    // SAFETY: 只在作用域内借用底层 Metal 设备查询能力，不保留引用。
    unsafe {
        device.as_hal::<Metal>().is_some_and(|d| {
            let yes: bool = msg_send![cls, supportsDevice: &**d.raw_device()];
            yes
        })
    }
}

/// 在独立作用域内访问单张 `wgpu::Texture` 的底层 `MTLTexture`，返回前立即释放 `SnatchLock`。
pub(crate) fn with_mtl_texture<R>(
    tex: &Texture,
    f: impl FnOnce(&ProtocolObject<dyn MTLTexture>) -> R,
) -> Result<R, String> {
    // SAFETY: 仅在回调期间借用底层 Metal 贴图，guard 在函数返回前释放，避免递归获取 SnatchLock。
    let guard = unsafe { tex.as_hal::<Metal>() }.ok_or("拿不到底层贴图")?;
    Ok(f(guard.raw_handle()))
}

/// 保留底层 `MTLTexture` 引用并立即释放 `wgpu` 读锁，便于后续多个贴图一起传给 Metal / MetalFX。
pub(crate) fn retain_mtl_texture(tex: &Texture) -> Result<Retained<NSObject>, String> {
    with_mtl_texture(tex, |raw| unsafe {
        let ptr: *mut NSObject = msg_send![raw, retain];
        Retained::from_raw(ptr).ok_or_else(|| "保留底层贴图失败".to_string())
    })?
}

/// 读取底层 `MTLTexture` 的 `usage` 位掩码。
pub(crate) fn mtl_texture_usage(tex: &NSObject) -> usize {
    // SAFETY: `tex` 是有效的 `id<MTLTexture>`。
    unsafe { msg_send![tex, usage] }
}

/// 将 `wgpu::TextureFormat` 转为对应的 `MTLPixelFormat`。
pub(crate) fn mtl_pixel_format(format: TextureFormat) -> Result<MTLPixelFormat, String> {
    match format {
        TextureFormat::Rgba16Float => Ok(MTLPixelFormat::RGBA16Float),
        TextureFormat::Rgba8Unorm => Ok(MTLPixelFormat::RGBA8Unorm),
        TextureFormat::Rgba8UnormSrgb => Ok(MTLPixelFormat::RGBA8Unorm_sRGB),
        TextureFormat::Bgra8Unorm => Ok(MTLPixelFormat::BGRA8Unorm),
        TextureFormat::Bgra8UnormSrgb => Ok(MTLPixelFormat::BGRA8Unorm_sRGB),
        TextureFormat::Depth32Float => Ok(MTLPixelFormat::Depth32Float),
        TextureFormat::Rg16Float => Ok(MTLPixelFormat::RG16Float),
        TextureFormat::R8Unorm => Ok(MTLPixelFormat::R8Unorm),
        TextureFormat::R16Float => Ok(MTLPixelFormat::R16Float),
        other => Err(format!("不支持的 Metal 贴图格式：{other:?}")),
    }
}

/// 在当前 Metal 设备上创建一张 2D 私有贴图（用于锐化或插帧中间缓冲）。
pub(crate) fn create_private_texture(
    device: &Device,
    size: [u32; 2],
    format: MTLPixelFormat,
    usage: usize,
) -> Result<Retained<NSObject>, String> {
    let cls = AnyClass::get(c"MTLTextureDescriptor").ok_or("找不到 MTLTextureDescriptor")?;
    // SAFETY: `MTLTextureDescriptor` 与 `newTextureWithDescriptor:` 为 Metal 基础 API。
    unsafe {
        let desc: Retained<NSObject> = msg_send![
            cls,
            texture2DDescriptorWithPixelFormat: format,
            width: size[0] as usize,
            height: size[1] as usize,
            mipmapped: false
        ];
        let _: () = msg_send![&desc, setStorageMode: STORAGE_MODE_PRIVATE];
        let _: () = msg_send![&desc, setUsage: usage];
        let hal = device.as_hal::<Metal>().ok_or("不是 Metal 设备")?;
        let raw: Option<Retained<NSObject>> =
            msg_send![&**hal.raw_device(), newTextureWithDescriptor: &*desc];
        raw.ok_or_else(|| "创建私有 Metal 贴图失败".to_string())
    }
}

/// 在同一 `MTLCommandBuffer` 内执行整张 2D 贴图拷贝（`src` -> `dst`）。
///
/// # Safety
/// `cmd_buf` 必须没有未结束的编码器；`src` 和 `dst` 必须为同尺寸同格式的 `MTLTexture`。
pub(crate) unsafe fn blit_texture(
    cmd_buf: &ProtocolObject<dyn objc2_metal::MTLCommandBuffer>,
    src: &NSObject,
    dst: &NSObject,
    size: [u32; 2],
) -> Result<(), String> {
    let enc: Option<Retained<NSObject>> = msg_send![cmd_buf, blitCommandEncoder];
    let enc = enc.ok_or("拿不到 Metal Blit 编码器")?;
    let origin = MtlExtent { x: 0, y: 0, z: 0 };
    let extent = MtlExtent {
        x: size[0] as usize,
        y: size[1] as usize,
        z: 1,
    };
    let _: () = msg_send![
        &enc,
        copyFromTexture: src,
        sourceSlice: 0usize,
        sourceLevel: 0usize,
        sourceOrigin: origin,
        sourceSize: extent,
        toTexture: dst,
        destinationSlice: 0usize,
        destinationLevel: 0usize,
        destinationOrigin: origin
    ];
    let _: () = msg_send![&enc, endEncoding];
    Ok(())
}

/// 探测 macOS Metal GPU 家族与 MetalFX 各模块支持情况，写入 `GpuReport.details`。
pub(crate) fn probe_gpu_details(device: &Device) -> Vec<(String, String)> {
    let family = probe_metal_family(device);
    let temporal = supports_device(c"MTLFXTemporalScalerDescriptor", device);
    let spatial = supports_device(c"MTLFXSpatialScalerDescriptor", device);
    let interp = supports_device(c"MTLFXFrameInterpolatorDescriptor", device);
    vec![
        ("metal_family".into(), family),
        ("metalfx_temporal".into(), temporal.to_string()),
        ("metalfx_spatial".into(), spatial.to_string()),
        ("metalfx_frame_interpolation".into(), interp.to_string()),
    ]
}

fn probe_metal_family(device: &Device) -> String {
    // SAFETY: 仅查询设备支持的 `MTLGPUFamily` 枚举值。
    unsafe {
        let Some(hal) = device.as_hal::<Metal>() else {
            return "unknown".into();
        };
        let raw = &**hal.raw_device();
        let has = |id: isize| -> bool { msg_send![raw, supportsFamily: id] };
        let gen = if has(5002) {
            Some("Metal 4")
        } else if has(5001) {
            Some("Metal 3")
        } else {
            None
        };
        let apple = [
            (1011, "Apple11"),
            (1010, "Apple10"),
            (1009, "Apple9"),
            (1008, "Apple8"),
            (1007, "Apple7"),
            (2002, "Mac2"),
        ]
        .into_iter()
        .find_map(|(id, name)| has(id).then_some(name));
        match (gen, apple) {
            (Some(g), Some(a)) => format!("{g} ({a})"),
            (Some(g), None) => g.into(),
            (None, Some(a)) => a.into(),
            (None, None) => "Metal 2".into(),
        }
    }
}
