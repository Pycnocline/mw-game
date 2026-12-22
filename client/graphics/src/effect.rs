//! 场景画完后的附加通道接口：读场景深度，往场景颜色上叠加。默认没有装任何通道。
use crate::Renderer;
use glam::{Mat4, Vec3};
use wgpu::{CommandEncoder, Device, ErrorFilter, Queue, TextureFormat, TextureView};

/// 一帧场景通道画完后能拿到的东西。
pub struct SceneInputs<'a> {
    /// 单采样的场景颜色，可作渲染目标叠加。
    pub color: &'a TextureView,
    pub format: TextureFormat,
    /// 颜色是线性亮度（高档泛光路径）还是显示编码。
    pub linear: bool,
    /// 场景深度。
    pub depth: &'a TextureView,
    /// 深度的采样数。
    pub samples: u32,
    pub size: [u32; 2],
    /// 实际绘制用的视图投影矩阵。
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// 指向太阳的单位向量。
    pub sun: Vec3,
    /// 白天亮度，0 到 1。
    pub daylight: f32,
}

/// 附加通道的实现方。
pub trait SceneEffect {
    /// 录制本帧的计算和绘制。
    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    );
}

impl Renderer {
    /// 按名字装上附加通道，同名的换掉。多个通道按装上的先后顺序画。
    /// 创建时显卡报错就返回原因，照原样画。
    pub fn set_scene_effect(
        &mut self,
        name: &'static str,
        make: impl FnOnce(&Device) -> Box<dyn SceneEffect>,
    ) -> Result<(), String> {
        let device = &self.screen.device;
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let effect = make(device);
        if let Some(e) = pollster::block_on(validation.pop()) {
            return Err(e.to_string());
        }
        self.remove_scene_effect(name);
        self.effects.push((name, effect));
        Ok(())
    }

    /// 撤掉这个名字的附加通道。
    pub fn remove_scene_effect(&mut self, name: &str) {
        self.effects.retain(|(n, _)| *n != name);
    }
}
