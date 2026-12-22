//! `egui` 界面通道的管线、顶点格式、纹理上传与裁剪矩形换算辅助。
use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use egui::epaint::ImageData;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlendFactor, MTLBlendOperation, MTLDevice, MTLOrigin, MTLRegion,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLSamplerAddressMode,
    MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerState, MTLScissorRect, MTLSize,
    MTLTexture, MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry, HUD_WGSL};
use crate::surface::OUTPUT_FORMAT;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct HudUniforms {
    pub(crate) screen_size: [f32; 2],
    pub(crate) _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct HudVertex {
    pub(crate) pos: [f32; 2],
    pub(crate) uv: [f32; 2],
    pub(crate) color: [f32; 4],
}

pub(crate) type HudPso = Retained<ProtocolObject<dyn MTLRenderPipelineState>>;
pub(crate) type HudSampler = Retained<ProtocolObject<dyn MTLSamplerState>>;

/// 创建 `egui` 预乘 sRGBA 混合管线与采样器。
pub(crate) fn build_hud_pipeline(device: &MetalDevice) -> Result<(HudPso, HudSampler), String> {
    let bindings = [
        ResourceMapEntry {
            group: 0,
            binding: 0,
            slot: BindingSlot::Buffer(0),
        },
        ResourceMapEntry {
            group: 0,
            binding: 1,
            slot: BindingSlot::Texture(0),
        },
        ResourceMapEntry {
            group: 0,
            binding: 2,
            slot: BindingSlot::Sampler(0),
        },
    ];
    let lib = compile_library(&device.raw, HUD_WGSL, &bindings)?;
    let vs = lib.function("vs_hud")?;
    let fs = lib.function("fs_hud")?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(Some(&fs));
    let vd = hud_vertex_descriptor();
    desc.setVertexDescriptor(Some(&vd));
    // SAFETY: 附件索引 0 有效；egui 输出为预乘 sRGBA。
    unsafe {
        let ca = desc.colorAttachments().objectAtIndexedSubscript(0);
        ca.setPixelFormat(OUTPUT_FORMAT);
        ca.setBlendingEnabled(true);
        ca.setSourceRGBBlendFactor(MTLBlendFactor::One);
        ca.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
        ca.setRgbBlendOperation(MTLBlendOperation::Add);
        ca.setSourceAlphaBlendFactor(MTLBlendFactor::OneMinusDestinationAlpha);
        ca.setDestinationAlphaBlendFactor(MTLBlendFactor::One);
        ca.setAlphaBlendOperation(MTLBlendOperation::Add);
    }
    let pso = device.create_render_pipeline(&desc)?;

    let sdesc = MTLSamplerDescriptor::new();
    sdesc.setMinFilter(MTLSamplerMinMagFilter::Linear);
    sdesc.setMagFilter(MTLSamplerMinMagFilter::Linear);
    sdesc.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
    sdesc.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
    let sampler = device
        .raw
        .newSamplerStateWithDescriptor(&sdesc)
        .ok_or_else(|| "创建 HUD MTLSamplerState 失败".to_string())?;
    Ok((pso, sampler))
}

/// 从 `egui::ImageData` 提取紧凑 RGBA8 像素数据。
pub(crate) fn extract_rgba(image: &ImageData) -> (usize, usize, Vec<u8>) {
    match image {
        ImageData::Color(color) => {
            let [w, h] = color.size;
            let mut bytes = Vec::with_capacity(w * h * 4);
            for p in &color.pixels {
                bytes.extend_from_slice(&p.to_array());
            }
            (w, h, bytes)
        }
    }
}

/// 将 RGBA8 像素块写入目标 `MTLTexture` 的指定子区域。
pub(crate) fn upload_region(
    tex: &ProtocolObject<dyn MTLTexture>,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    rgba: &[u8],
) {
    let region = MTLRegion {
        origin: MTLOrigin { x, y, z: 0 },
        size: MTLSize {
            width,
            height,
            depth: 1,
        },
    };
    // SAFETY: `rgba` 长度等于 `width * height * 4`，区域在纹理范围内。
    unsafe {
        tex.replaceRegion_mipmapLevel_withBytes_bytesPerRow(
            region,
            0,
            NonNull::new_unchecked(rgba.as_ptr() as *mut std::ffi::c_void),
            width * 4,
        );
    }
}

/// 将 `egui` 逻辑裁剪矩形转换为夹紧到输出尺寸的 `MTLScissorRect`。
pub(crate) fn clip_rect_to_scissor(
    rect: egui::Rect,
    output_size: [u32; 2],
    ppp: f32,
) -> Option<MTLScissorRect> {
    let max_w = output_size[0] as i64;
    let max_h = output_size[1] as i64;
    let min_x = ((rect.min.x * ppp).floor() as i64).clamp(0, max_w);
    let min_y = ((rect.min.y * ppp).floor() as i64).clamp(0, max_h);
    let max_x = ((rect.max.x * ppp).ceil() as i64).clamp(0, max_w);
    let max_y = ((rect.max.y * ppp).ceil() as i64).clamp(0, max_h);
    if max_x <= min_x || max_y <= min_y {
        return None;
    }
    Some(MTLScissorRect {
        x: min_x as usize,
        y: min_y as usize,
        width: (max_x - min_x) as usize,
        height: (max_y - min_y) as usize,
    })
}

fn hud_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..3 与缓冲槽 1 对齐 `HudVertex` 布局。
    unsafe {
        let a0 = vd.attributes().objectAtIndexedSubscript(0);
        a0.setFormat(MTLVertexFormat::Float2);
        a0.setOffset(0);
        a0.setBufferIndex(1);

        let a1 = vd.attributes().objectAtIndexedSubscript(1);
        a1.setFormat(MTLVertexFormat::Float2);
        a1.setOffset(8);
        a1.setBufferIndex(1);

        let a2 = vd.attributes().objectAtIndexedSubscript(2);
        a2.setFormat(MTLVertexFormat::Float4);
        a2.setOffset(16);
        a2.setBufferIndex(1);

        let layout = vd.layouts().objectAtIndexedSubscript(1);
        layout.setStride(std::mem::size_of::<HudVertex>());
        layout.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
