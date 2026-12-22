//! MetalFX 后处理锐化通道：沿用与自研超分一致的四邻域限幅锐化，避免白边与过冲。
//!
//! 仅在 `sharpness > 0` 时启用，直接编码在同一个 `MTLCommandBuffer` 末尾，
//! 不增加额外的 `wgpu::CommandEncoder` 提交；`sharpness <= 0` 时零额外开销、不分配中间贴图。
use super::fx::{self, MtlExtent, USAGE_RENDER_TARGET, USAGE_SHADER_READ, USAGE_SHADER_WRITE};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2_foundation::NSString;
use objc2_metal::{MTLCommandBuffer, MTLPixelFormat};
use std::ffi::c_void;
use std::ptr::null_mut;
use wgpu::hal::api::Metal;
use wgpu::Device;

const MSL_SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

kernel void metalfx_sharpen(
    texture2d<float, access::read> src [[texture(0)]],
    texture2d<float, access::write> dst [[texture(1)]],
    constant float &amount [[buffer(0)]],
    uint2 gid [[thread_position_in_grid]]
) {
    uint w = dst.get_width();
    uint h = dst.get_height();
    if (gid.x >= w || gid.y >= h) {
        return;
    }
    int2 p = int2(gid);
    int2 last = int2(int(w) - 1, int(h) - 1);
    float4 center = src.read(uint2(p));
    float3 c = center.rgb;
    float3 n = src.read(uint2(clamp(p - int2(0, 1), int2(0), last))).rgb;
    float3 s = src.read(uint2(clamp(p + int2(0, 1), int2(0), last))).rgb;
    float3 l = src.read(uint2(clamp(p - int2(1, 0), int2(0), last))).rgb;
    float3 r = src.read(uint2(clamp(p + int2(1, 0), int2(0), last))).rgb;
    float3 low = min(c, min(min(n, s), min(l, r)));
    float3 high = max(c, max(max(n, s), max(l, r)));
    float3 sharpened = c + (c - (n + s + l + r) * 0.25f) * amount;
    dst.write(float4(clamp(sharpened, low, high), center.a), gid);
}
"#;

/// 原生 Metal 计算锐化管线与按需分配的私有中间贴图。
pub(crate) struct Sharpen {
    pipeline: Retained<NSObject>,
    scratch: Option<(Retained<NSObject>, [u32; 2])>,
}

// SAFETY: `MTLComputePipelineState` 与私有 `MTLTexture` 仅经 `&mut System` 访问。
unsafe impl Send for Sharpen {}

impl Sharpen {
    /// 编译内置 MSL 锐化计算着色器。
    pub(crate) fn new(device: &Device) -> Result<Self, String> {
        let source = NSString::from_str(MSL_SOURCE);
        let entry = NSString::from_str("metalfx_sharpen");
        // SAFETY: 调用 Metal 标准着色器与计算管线编译接口。
        unsafe {
            let hal = device.as_hal::<Metal>().ok_or("不是 Metal 设备")?;
            let raw = &**hal.raw_device();
            let mut err: *mut NSObject = null_mut();
            let lib: Option<Retained<NSObject>> = msg_send![
                raw,
                newLibraryWithSource: &*source,
                options: None::<&NSObject>,
                error: &mut err
            ];
            let lib = lib.ok_or_else(|| format!("编译锐化着色器失败：{}", describe(err)))?;
            let func: Option<Retained<NSObject>> = msg_send![&lib, newFunctionWithName: &*entry];
            let func = func.ok_or("找不到 metalfx_sharpen 入口函数")?;
            let mut pipe_err: *mut NSObject = null_mut();
            let pipeline: Option<Retained<NSObject>> = msg_send![
                raw,
                newComputePipelineStateWithFunction: &*func,
                error: &mut pipe_err
            ];
            let pipeline =
                pipeline.ok_or_else(|| format!("创建锐化管线失败：{}", describe(pipe_err)))?;
            Ok(Self {
                pipeline,
                scratch: None,
            })
        }
    }

    /// 尺寸变化时释放旧中间贴图，下一次需要锐化时按需重建。
    pub(crate) fn clear_scratch(&mut self) {
        self.scratch = None;
    }

    /// 获取或创建与输出尺寸一致的私有中间贴图。
    pub(crate) fn scratch(
        &mut self,
        device: &Device,
        display: [u32; 2],
    ) -> Result<&NSObject, String> {
        let matches = self.scratch.as_ref().is_some_and(|(_, s)| *s == display);
        if !matches {
            let usage = USAGE_SHADER_READ | USAGE_SHADER_WRITE | USAGE_RENDER_TARGET;
            let tex =
                fx::create_private_texture(device, display, MTLPixelFormat::RGBA16Float, usage)?;
            self.scratch = Some((tex, display));
        }
        Ok(&self.scratch.as_ref().expect("已创建").0)
    }

    /// 返回已备好的中间贴图。
    pub(crate) fn current_scratch(&self) -> Option<&NSObject> {
        self.scratch.as_ref().map(|(tex, _)| &**tex)
    }

    /// 在 `cmd_buf` 中编码一次全屏锐化：`src` -> `dst`。
    ///
    /// # Safety
    /// `cmd_buf` 须无进行中的编码器；`src` 具备可读权限，`dst` 具备可写权限且尺寸均为 `display`。
    pub(crate) unsafe fn encode(
        &self,
        cmd_buf: &ProtocolObject<dyn MTLCommandBuffer>,
        src: &NSObject,
        dst: &NSObject,
        display: [u32; 2],
        amount: f32,
    ) -> Result<(), String> {
        let enc: Option<Retained<NSObject>> = msg_send![cmd_buf, computeCommandEncoder];
        let enc = enc.ok_or("拿不到 Metal 计算编码器")?;
        let _: () = msg_send![&enc, setComputePipelineState: &*self.pipeline];
        let _: () = msg_send![&enc, setTexture: Some(src), atIndex: 0usize];
        let _: () = msg_send![&enc, setTexture: Some(dst), atIndex: 1usize];
        let ptr: *const c_void = (&amount as *const f32).cast();
        let _: () = msg_send![&enc, setBytes: ptr, length: size_of::<f32>(), atIndex: 0usize];
        let grid = MtlExtent {
            x: display[0] as usize,
            y: display[1] as usize,
            z: 1,
        };
        let group = MtlExtent { x: 16, y: 16, z: 1 };
        let _: () = msg_send![&enc, dispatchThreads: grid, threadsPerThreadgroup: group];
        let _: () = msg_send![&enc, endEncoding];
        Ok(())
    }
}

unsafe fn describe(err: *mut NSObject) -> String {
    if err.is_null() {
        return "未知错误".into();
    }
    let desc: Option<Retained<NSString>> = msg_send![err, localizedDescription];
    desc.map_or_else(|| "未知错误".into(), |s| s.to_string())
}
