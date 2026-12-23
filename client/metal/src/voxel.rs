//! 原生 Metal 体素区块存储与绘制：按 `[i32; 3]` 坐标和单调修订号管理 `MTLBuffer`。
use std::collections::HashMap;
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLDepthStencilState, MTLDevice, MTLIndexType, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineState, MTLResourceOptions, MTLVertexDescriptor,
    MTLVertexFormat, MTLVertexStepFunction,
};

use crate::device::MetalDevice;
use crate::scene::build_mrt_pipeline;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry, VOXEL_WGSL};
use crate::types::VoxelVertex;

struct ChunkGpu {
    revision: u64,
    vertex_buf: Retained<ProtocolObject<dyn MTLBuffer>>,
    index_buf: Retained<ProtocolObject<dyn MTLBuffer>>,
    index_count: usize,
}

/// 原生体素区块网格仓库与管线。
pub(crate) struct VoxelStore {
    pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    chunks: HashMap<[i32; 3], ChunkGpu>,
}

impl VoxelStore {
    /// 编译体素着色器并构建与场景共享同一套 MRT 附件的渲染管线。
    pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
        let bindings = [ResourceMapEntry {
            group: 0,
            binding: 0,
            slot: BindingSlot::Buffer(0),
        }];
        let lib = compile_library(&device.raw, VOXEL_WGSL, &bindings)?;
        let vd = voxel_vertex_descriptor();
        let pso = build_mrt_pipeline(device, &lib, "vs_voxel", "fs_voxel", Some(&vd))?;
        Ok(Self {
            pso,
            chunks: HashMap::new(),
        })
    }

    /// 上传或更新区块网格。遵守决策 0003 原则 3：修订号不高于已存版本时直接丢弃。
    /// 返回是否实际接受并更新了显存资源。
    pub(crate) fn upload_chunk(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        key: [i32; 3],
        revision: u64,
        vertices: &[VoxelVertex],
        indices: &[u32],
    ) -> bool {
        if let Some(existing) = self.chunks.get(&key) {
            if revision <= existing.revision {
                return false;
            }
        }
        if vertices.is_empty() || indices.is_empty() {
            self.chunks.remove(&key);
            return true;
        }
        let v_bytes: &[u8] = bytemuck::cast_slice(vertices);
        let i_bytes: &[u8] = bytemuck::cast_slice(indices);
        // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
        let Some(vertex_buf) = (unsafe {
            device.newBufferWithBytes_length_options(
                NonNull::new_unchecked(v_bytes.as_ptr() as *mut std::ffi::c_void),
                v_bytes.len(),
                MTLResourceOptions::StorageModeShared,
            )
        }) else {
            return false;
        };
        // SAFETY: 源切片非空且在同步拷贝调用期间保持有效。
        let Some(index_buf) = (unsafe {
            device.newBufferWithBytes_length_options(
                NonNull::new_unchecked(i_bytes.as_ptr() as *mut std::ffi::c_void),
                i_bytes.len(),
                MTLResourceOptions::StorageModeShared,
            )
        }) else {
            return false;
        };
        self.chunks.insert(
            key,
            ChunkGpu {
                revision,
                vertex_buf,
                index_buf,
                index_count: indices.len(),
            },
        );
        true
    }

    /// 移除指定坐标的区块显存资源；返回是否原本存在。
    pub(crate) fn remove_chunk(&mut self, key: [i32; 3]) -> bool {
        self.chunks.remove(&key).is_some()
    }

    /// 当前已上传到显存的区块数量。
    pub(crate) fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 原生 Metal 后端尚未接入纹理数组与透明公告板通道，粒子明确降级为不绘制（#2609）。
    #[allow(dead_code)]
    pub(crate) fn supports_particles(&self) -> bool {
        false
    }

    /// 在当前活跃的场景 `MTLRenderCommandEncoder` 中绘制所有体素区块。
    /// 返回 `(区块数, 三角形数)`。
    pub(crate) fn encode(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        depth_state: &ProtocolObject<dyn MTLDepthStencilState>,
    ) -> (u32, u32) {
        if self.chunks.is_empty() {
            return (0, 0);
        }
        encoder.setRenderPipelineState(&self.pso);
        encoder.setDepthStencilState(Some(depth_state));
        let mut chunks_drawn = 0u32;
        let mut triangles = 0u32;
        for chunk in self.chunks.values() {
            // SAFETY: 缓冲与索引数在上传时经校验一致，均归属当前设备。
            unsafe {
                encoder.setVertexBuffer_offset_atIndex(Some(&chunk.vertex_buf), 0, 1);
                encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                    MTLPrimitiveType::Triangle,
                    chunk.index_count,
                    MTLIndexType::UInt32,
                    &chunk.index_buf,
                    0,
                );
            }
            chunks_drawn += 1;
            triangles += (chunk.index_count / 3) as u32;
        }
        (chunks_drawn, triangles)
    }
}

fn voxel_vertex_descriptor() -> Retained<MTLVertexDescriptor> {
    let vd = MTLVertexDescriptor::new();
    // SAFETY: 属性索引 0..4 与缓冲槽 1 精确匹配 `VoxelVertex` (`#[repr(C)]`)。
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
        a2.setFormat(MTLVertexFormat::Float4);
        a2.setOffset(24);
        a2.setBufferIndex(1);

        let a3 = vd.attributes().objectAtIndexedSubscript(3);
        a3.setFormat(MTLVertexFormat::Float2);
        a3.setOffset(40);
        a3.setBufferIndex(1);

        let layout = vd.layouts().objectAtIndexedSubscript(1);
        layout.setStride(std::mem::size_of::<VoxelVertex>());
        layout.setStepFunction(MTLVertexStepFunction::PerVertex);
    }
    vd
}
