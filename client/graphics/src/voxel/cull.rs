//! 不透明区块的两遍剔除接口。渲染器只负责分两遍画，判断谁看得见由实现方决定。
//!
//! 一帧的顺序：[`ChunkCuller::first`] → 画第一遍 → [`ChunkCuller::second`] → 画第二遍。
//! 两遍合起来必须画到每个看得见的区块，画面才和不剔除时一致。
//! 实现方返回的缓冲与 [`CullFrame::commands`] 一一对应，不画的项把实例数写成 0；
//! 缓冲须带 `INDIRECT` 用途。只在支持间接多绘的设备上启用。

pub use super::batch::DrawIndexedIndirectArgs;
use glam::{Mat4, Vec3};
use wgpu::{Buffer, CommandEncoder, Device, Queue, TextureView};

/// 网格最多伸出所在区块多少方块；区块包围盒要按它外扩。
pub const OVERHANG: f32 = super::select::OVERHANG;

/// 本帧的剔除输入。
pub struct CullFrame<'a> {
    /// 本帧视锥内的不透明区块。`first_instance` 是区块槽位号。
    pub commands: &'a [DrawIndexedIndirectArgs],
    /// `commands` 的版本号；没变时内容也没变。
    pub revision: u64,
    /// 按槽位号排列的区块最小角，每项 `vec4<f32>`。扩容时会换成新缓冲。
    pub origins: &'a Buffer,
    /// 实际绘制用的视图投影矩阵，以 `eye` 为原点：乘之前先减去它。
    pub eye_proj: Mat4,
    pub eye: Vec3,
}

/// 第一遍写好的场景深度。
pub struct CullDepth<'a> {
    pub view: &'a TextureView,
    pub size: [u32; 2],
    /// 1 或多重采样数。
    pub samples: u32,
}

/// 两遍剔除的实现方。
pub trait ChunkCuller {
    /// 主通道之前调用，返回第一遍的间接参数。
    fn first(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &CullFrame<'_>,
    ) -> Buffer;

    /// 第一遍画完后调用，返回第二遍的间接参数。
    fn second(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &CullFrame<'_>,
        depth: &CullDepth<'_>,
    ) -> Buffer;
}
