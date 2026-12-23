//! 原生 Metal 场景管线：天空、光照立方体、深度缓冲、运动矢量与全屏解析。
mod setup;

use std::ptr::NonNull;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_scene::scene::{Cube, Frame};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCompareFunction, MTLCullMode,
    MTLDepthStencilState, MTLDevice, MTLIndexType, MTLLoadAction, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPassDescriptor, MTLRenderPipelineState, MTLResourceOptions,
    MTLSamplerState, MTLStoreAction, MTLTexture, MTLViewport, MTLWinding,
};

use crate::device::MetalDevice;
use crate::shader::{compile_library, BindingSlot, ResourceMapEntry, BLIT_WGSL, SCENE_WGSL};
use crate::targets::CameraStep;

pub(crate) use self::setup::build_mrt_pipeline;
use self::setup::{
    build_blit_pipeline, build_unit_cube, cube_vertex_descriptor, make_depth_state,
    make_linear_sampler, CubeInstance,
};

/// 场景与体素着色器共用的每帧统一缓冲布局。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SceneUniforms {
    pub(crate) view_proj: [f32; 16],
    pub(crate) unjittered_vp: [f32; 16],
    pub(crate) prev_unjittered_vp: [f32; 16],
    pub(crate) inv_vp: [f32; 16],
    pub(crate) prev_sky_vp: [f32; 16],
    pub(crate) eye_time: [f32; 4],
    pub(crate) sun_dir: [f32; 4],
    pub(crate) sky_zenith: [f32; 4],
    pub(crate) sky_horizon: [f32; 4],
}

impl SceneUniforms {
    /// 按相机步进与一天中的时间 `time_of_day` (`0.0..=1.0`, `0.5` 为正午) 生成统一数据。
    pub(crate) fn build(step: &CameraStep, seconds: f32, time_of_day: f32) -> Self {
        let angle = (time_of_day.rem_euclid(1.0) - 0.25) * std::f32::consts::TAU;
        let elevation = angle.sin();
        let sun = Vec3::new(angle.cos() * 0.65, elevation.max(0.08), 0.45).normalize();
        let day = ((elevation + 0.15) / 1.15).clamp(0.0, 1.0);
        let zenith = Vec3::new(0.06, 0.10, 0.22).lerp(Vec3::new(0.20, 0.56, 0.88), day);
        let horizon = Vec3::new(0.14, 0.18, 0.28).lerp(Vec3::new(0.80, 0.90, 0.96), day);
        Self {
            view_proj: step.eye_proj_jittered.to_cols_array(),
            unjittered_vp: step.unjittered_vp.to_cols_array(),
            prev_unjittered_vp: step.prev_unjittered_vp.to_cols_array(),
            inv_vp: step.inv_eye_proj.to_cols_array(),
            prev_sky_vp: step.prev_sky_vp.to_cols_array(),
            eye_time: [step.eye.x, step.eye.y, step.eye.z, seconds],
            sun_dir: [sun.x, sun.y, sun.z, day],
            sky_zenith: [zenith.x, zenith.y, zenith.z, 1.0],
            sky_horizon: [horizon.x, horizon.y, horizon.z, 1.0],
        }
    }
}

type CubeBatch = (usize, Retained<ProtocolObject<dyn MTLBuffer>>);

/// 场景渲染器：持有天空、立方体、深度状态和全屏解析管线。
pub(crate) struct ScenePass {
    sky_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    cube_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    blit_pso: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    depth_write: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    depth_sky: Retained<ProtocolObject<dyn MTLDepthStencilState>>,
    linear_sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
    unit_vb: Retained<ProtocolObject<dyn MTLBuffer>>,
    unit_ib: Retained<ProtocolObject<dyn MTLBuffer>>,
}

impl ScenePass {
    /// 编译场景与全屏解析着色器，构建原生 Metal 管线与单位立方体网格。
    pub(crate) fn new(device: &MetalDevice) -> Result<Self, String> {
        let scene_bindings = [ResourceMapEntry {
            group: 0,
            binding: 0,
            slot: BindingSlot::Buffer(0),
        }];
        let scene_lib = compile_library(&device.raw, SCENE_WGSL, &scene_bindings)?;
        let sky_pso = build_mrt_pipeline(device, &scene_lib, "vs_sky", "fs_sky", None)?;
        let cube_vd = cube_vertex_descriptor();
        let cube_pso =
            build_mrt_pipeline(device, &scene_lib, "vs_cube", "fs_cube", Some(&cube_vd))?;

        let blit_bindings = [
            ResourceMapEntry {
                group: 0,
                binding: 0,
                slot: BindingSlot::Texture(0),
            },
            ResourceMapEntry {
                group: 0,
                binding: 1,
                slot: BindingSlot::Sampler(0),
            },
        ];
        let blit_lib = compile_library(&device.raw, BLIT_WGSL, &blit_bindings)?;
        let blit_pso = build_blit_pipeline(device, &blit_lib)?;

        let depth_write = make_depth_state(&device.raw, MTLCompareFunction::Less, true)?;
        let depth_sky = make_depth_state(&device.raw, MTLCompareFunction::LessEqual, false)?;
        let linear_sampler = make_linear_sampler(&device.raw)?;
        let (unit_vb, unit_ib) = build_unit_cube(&device.raw)?;

        Ok(Self {
            sky_pso,
            cube_pso,
            blit_pso,
            depth_write,
            depth_sky,
            linear_sampler,
            unit_vb,
            unit_ib,
        })
    }

    /// 供体素通道复用的标准深度测试状态（`Less` + 写深度）。
    pub(crate) fn depth_write_state(&self) -> &ProtocolObject<dyn MTLDepthStencilState> {
        &self.depth_write
    }

    /// 收集当前帧全部立方体实例，并在同一个 `MTLRenderCommandEncoder` 内绘制天空与立方体。
    pub(crate) fn encode_scene(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        uniforms: &SceneUniforms,
        frame: &Frame<'_>,
        render_size: [u32; 2],
    ) -> Result<u32, String> {
        encoder.setViewport(MTLViewport {
            originX: 0.0,
            originY: 0.0,
            width: render_size[0] as f64,
            height: render_size[1] as f64,
            znear: 0.0,
            zfar: 1.0,
        });
        encoder.setFrontFacingWinding(MTLWinding::CounterClockwise);
        encoder.setCullMode(MTLCullMode::None);

        let u_bytes = bytemuck::bytes_of(uniforms);
        // SAFETY: `u_bytes` 有效且长度 < 4 KiB，Metal 按值拷贝到命令缓冲内。
        unsafe {
            let ptr = NonNull::new_unchecked(u_bytes.as_ptr() as *mut std::ffi::c_void);
            encoder.setVertexBytes_length_atIndex(ptr, u_bytes.len(), 0);
            encoder.setFragmentBytes_length_atIndex(ptr, u_bytes.len(), 0);
        }

        encoder.setRenderPipelineState(&self.sky_pso);
        encoder.setDepthStencilState(Some(&self.depth_sky));
        // SAFETY: 顶点着色器按 vertex_index 0..3 生成全屏三角形。
        unsafe {
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
        }

        let Some((count, ibuf)) = self.upload_cubes(device, frame)? else {
            return Ok(0);
        };
        encoder.setRenderPipelineState(&self.cube_pso);
        encoder.setDepthStencilState(Some(&self.depth_write));
        // SAFETY: 顶点/每帧独立实例/索引缓冲均归属同一设备且长度匹配，由命令缓冲持有至执行完毕。
        unsafe {
            encoder.setVertexBuffer_offset_atIndex(Some(&self.unit_vb), 0, 1);
            encoder.setVertexBuffer_offset_atIndex(Some(&ibuf), 0, 2);
            encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset_instanceCount(
                MTLPrimitiveType::Triangle,
                36,
                MTLIndexType::UInt32,
                &self.unit_ib,
                0,
                count,
            );
        }
        Ok(count as u32)
    }

    /// 把场景或超分结果（`RGBA16Float`）解析写入最终输出目标（`BGRA8Unorm`）。
    pub(crate) fn encode_blit(
        &self,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        src: &ProtocolObject<dyn MTLTexture>,
        dst: &ProtocolObject<dyn MTLTexture>,
        output_size: [u32; 2],
    ) -> Result<(), String> {
        let pass = MTLRenderPassDescriptor::new();
        // SAFETY: 索引 0 为主颜色附件。
        let att = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
        att.setTexture(Some(dst));
        att.setLoadAction(MTLLoadAction::DontCare);
        att.setStoreAction(MTLStoreAction::Store);
        let encoder = cmd
            .renderCommandEncoderWithDescriptor(&pass)
            .ok_or_else(|| "创建全屏解析 RenderCommandEncoder 失败".to_string())?;
        encoder.setViewport(MTLViewport {
            originX: 0.0,
            originY: 0.0,
            width: output_size[0] as f64,
            height: output_size[1] as f64,
            znear: 0.0,
            zfar: 1.0,
        });
        encoder.setRenderPipelineState(&self.blit_pso);
        // SAFETY: `src` 与采样器来自同一设备并绑定到编译时指定的槽位 0。
        unsafe {
            encoder.setFragmentTexture_atIndex(Some(src), 0);
            encoder.setFragmentSamplerState_atIndex(Some(&self.linear_sampler), 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
        }
        encoder.endEncoding();
        Ok(())
    }

    fn upload_cubes(
        &self,
        device: &ProtocolObject<dyn MTLDevice>,
        frame: &Frame<'_>,
    ) -> Result<Option<CubeBatch>, String> {
        let total = frame.landscape.len() + frame.structures.len() + frame.moving.len();
        if total == 0 {
            return Ok(None);
        }
        let mut instances = Vec::with_capacity(total);
        for cube in frame
            .landscape
            .iter()
            .chain(frame.structures)
            .chain(frame.moving)
        {
            instances.push(pack_cube(cube));
        }
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        // SAFETY: `bytes` 有效且非空，Metal 按值拷贝到每帧独立的 `MTLBuffer`，避免异步帧间竞态。
        let buf = unsafe {
            let ptr = NonNull::new_unchecked(bytes.as_ptr() as *mut std::ffi::c_void);
            device.newBufferWithBytes_length_options(
                ptr,
                bytes.len(),
                MTLResourceOptions::StorageModeShared,
            )
        }
        .ok_or_else(|| "分配立方体实例 MTLBuffer 失败".to_string())?;
        Ok(Some((total, buf)))
    }
}

fn pack_cube(c: &Cube) -> CubeInstance {
    let r = ((c.color >> 16) & 0xff) as f32 / 255.0;
    let g = ((c.color >> 8) & 0xff) as f32 / 255.0;
    let b = (c.color & 0xff) as f32 / 255.0;
    CubeInstance {
        center: c.center.map(|v| v as f32),
        size: c.size,
        color: [r, g, b, c.glow],
    }
}
