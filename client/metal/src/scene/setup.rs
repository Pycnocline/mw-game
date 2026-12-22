//! 场景管线构建辅助：顶点描述符、MRT/解析管线、深度状态、采样器与单位立方体网格。
use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLCompareFunction, MTLDepthStencilDescriptor, MTLDepthStencilState, MTLDevice,
    MTLPixelFormat, MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLResourceOptions,
    MTLSamplerAddressMode, MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerState,
    MTLVertexDescriptor, MTLVertexFormat, MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::shader::CompiledLibrary;
use crate::surface::OUTPUT_FORMAT;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct UnitVertex {
    pub(crate) corner: [f32; 3],
    pub(crate) normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct CubeInstance {
    pub(crate) center: [f32; 3],
    pub(crate) size: [f32; 3],
    pub(crate) color: [f32; 4],
}

/// 创建写 `RGBA16Float` 颜色 + `RG16Float` 运动矢量 + `Depth32Float` 深度的 MRT 管线。
pub(crate) fn build_mrt_pipeline(
    device: &MetalDevice,
    lib: &CompiledLibrary,
    vs_name: &str,
    fs_name: &str,
    vd: Option<&MTLVertexDescriptor>,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let vs = lib.function(vs_name)?;
    let fs = lib.function(fs_name)?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(Some(&fs));
    if let Some(v) = vd {
        desc.setVertexDescriptor(Some(v));
    }
    // SAFETY: 附件索引 0 (color) 和 1 (motion) 在有效范围内。
    unsafe {
        desc.colorAttachments()
            .objectAtIndexedSubscript(0)
            .setPixelFormat(MTLPixelFormat::RGBA16Float);
        desc.colorAttachments()
            .objectAtIndexedSubscript(1)
            .setPixelFormat(MTLPixelFormat::RG16Float);
    }
    desc.setDepthAttachmentPixelFormat(MTLPixelFormat::Depth32Float);
    device.create_render_pipeline(&desc)
}

/// 创建将场景/超分结果写入最终输出表面的全屏解析管线。
pub(crate) fn build_blit_pipeline(
    device: &MetalDevice,
    lib: &CompiledLibrary,
) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
    let vs = lib.function("vs_blit")?;
    let fs = lib.function("fs_blit")?;
    let desc = MTLRenderPipelineDescriptor::new();
    desc.setVertexFunction(Some(&vs));
    desc.setFragmentFunction(Some(&fs));
    // SAFETY: 附件索引 0 为主颜色目标。
    unsafe {
        desc.colorAttachments()
            .objectAtIndexedSubscript(0)
            .setPixelFormat(OUTPUT_FORMAT);
    }
    device.create_render_pipeline(&desc)
}

/// 构建立方体单位网格（槽 1）与实例数据（槽 2）的顶点描述符。
pub(crate) fn cube_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..5 与缓冲槽 1..=2 对齐 `UnitVertex` / `CubeInstance` 布局。
    unsafe {
        let a0 = vd.attributes().objectAtIndexedSubscript(0);
        a0.setFormat(MTLVertexFormat::Float3);
        a0.setOffset(0);
        a0.setBufferIndex(1);

        let a1 = vd.attributes().objectAtIndexedSubscript(1);
        a1.setFormat(MTLVertexFormat::Float3);
        a1.setOffset(12);
        a1.setBufferIndex(1);

        let a2 = vd.attributes().objectAtIndexedSubscript(2);
        a2.setFormat(MTLVertexFormat::Float3);
        a2.setOffset(0);
        a2.setBufferIndex(2);

        let a3 = vd.attributes().objectAtIndexedSubscript(3);
        a3.setFormat(MTLVertexFormat::Float3);
        a3.setOffset(12);
        a3.setBufferIndex(2);

        let a4 = vd.attributes().objectAtIndexedSubscript(4);
        a4.setFormat(MTLVertexFormat::Float4);
        a4.setOffset(24);
        a4.setBufferIndex(2);

        let l1 = vd.layouts().objectAtIndexedSubscript(1);
        l1.setStride(std::mem::size_of::<UnitVertex>());
        l1.setStepFunction(MTLVertexStepFunction::PerVertex);

        let l2 = vd.layouts().objectAtIndexedSubscript(2);
        l2.setStride(std::mem::size_of::<CubeInstance>());
        l2.setStepFunction(MTLVertexStepFunction::PerInstance);
        l2.setStepRate(1);
    }
    vd
}

/// 创建深度测试状态。
pub(crate) fn make_depth_state(
    device: &ProtocolObject<dyn MTLDevice>,
    compare: MTLCompareFunction,
    write: bool,
) -> Result<Retained<ProtocolObject<dyn MTLDepthStencilState>>, String> {
    let desc = MTLDepthStencilDescriptor::new();
    desc.setDepthCompareFunction(compare);
    desc.setDepthWriteEnabled(write);
    device
        .newDepthStencilStateWithDescriptor(&desc)
        .ok_or_else(|| "创建 MTLDepthStencilState 失败".to_string())
}

/// 创建线性过滤、边缘钳制的采样器。
pub(crate) fn make_linear_sampler(
    device: &ProtocolObject<dyn MTLDevice>,
) -> Result<Retained<ProtocolObject<dyn MTLSamplerState>>, String> {
    let desc = MTLSamplerDescriptor::new();
    desc.setMinFilter(MTLSamplerMinMagFilter::Linear);
    desc.setMagFilter(MTLSamplerMinMagFilter::Linear);
    desc.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
    desc.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
    device
        .newSamplerStateWithDescriptor(&desc)
        .ok_or_else(|| "创建 MTLSamplerState 失败".to_string())
}

pub(crate) type MetalBuffer = Retained<ProtocolObject<dyn MTLBuffer>>;

/// 分配 24 顶点 / 36 索引的单位立方体网格缓冲。
pub(crate) fn build_unit_cube(
    device: &ProtocolObject<dyn MTLDevice>,
) -> Result<(MetalBuffer, MetalBuffer), String> {
    #[rustfmt::skip]
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0., 0., 1.],  [[-0.5,-0.5, 0.5], [ 0.5,-0.5, 0.5], [ 0.5, 0.5, 0.5], [-0.5, 0.5, 0.5]]),
        ([0., 0.,-1.],  [[ 0.5,-0.5,-0.5], [-0.5,-0.5,-0.5], [-0.5, 0.5,-0.5], [ 0.5, 0.5,-0.5]]),
        ([1., 0., 0.],  [[ 0.5,-0.5, 0.5], [ 0.5,-0.5,-0.5], [ 0.5, 0.5,-0.5], [ 0.5, 0.5, 0.5]]),
        ([-1.,0., 0.],  [[-0.5,-0.5,-0.5], [-0.5,-0.5, 0.5], [-0.5, 0.5, 0.5], [-0.5, 0.5,-0.5]]),
        ([0., 1., 0.],  [[-0.5, 0.5, 0.5], [ 0.5, 0.5, 0.5], [ 0.5, 0.5,-0.5], [-0.5, 0.5,-0.5]]),
        ([0.,-1., 0.],  [[-0.5,-0.5,-0.5], [ 0.5,-0.5,-0.5], [ 0.5,-0.5, 0.5], [-0.5,-0.5, 0.5]]),
    ];
    let mut verts = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (face_idx, (normal, corners)) in faces.iter().enumerate() {
        let base = (face_idx * 4) as u32;
        for &corner in corners {
            verts.push(UnitVertex {
                corner,
                normal: *normal,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let vb_bytes: &[u8] = bytemuck::cast_slice(&verts);
    let ib_bytes: &[u8] = bytemuck::cast_slice(&indices);
    // SAFETY: 源切片非空且在同步拷贝期间有效。
    let vb = unsafe {
        device.newBufferWithBytes_length_options(
            NonNull::new_unchecked(vb_bytes.as_ptr() as *mut std::ffi::c_void),
            vb_bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }
    .ok_or_else(|| "创建单位立方体顶点缓冲失败".to_string())?;
    // SAFETY: 源切片非空且在同步拷贝期间有效。
    let ib = unsafe {
        device.newBufferWithBytes_length_options(
            NonNull::new_unchecked(ib_bytes.as_ptr() as *mut std::ffi::c_void),
            ib_bytes.len(),
            MTLResourceOptions::StorageModeShared,
        )
    }
    .ok_or_else(|| "创建单位立方体索引缓冲失败".to_string())?;
    Ok((vb, ib))
}
