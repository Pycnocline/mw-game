//! 附加通道接口：渲染器之外的模块在固定的几处插进自己的绘制。默认没有装任何通道。
//!
//! 一帧里依次经过：[`SceneEffect::prepare`]（主通道之前）、[`SceneEffect::light`]（最高档打光之前）、[`SceneEffect::draw`]（不透明之后、
//! 天空之前，在场景通道里）、[`SceneEffect::record`]（场景全部画完之后）。用不到的不必实现。
use crate::grid::VoxelGrid;
use crate::Renderer;
use glam::{Mat4, Vec3};
use mw_scene::voxel::daylight::Daylight;
use std::ops::Deref;
use wgpu::{CommandEncoder, Device, ErrorFilter, Queue, RenderPass, TextureFormat, TextureView};

/// 水体吸收和散射的着色器函数（`shaders/top/water_body.wgsl`），远景通道拼进自己的源码，水色才和近处一致。
pub const WATER_BODY: &str = include_str!("voxel/shaders/top/water_body.wgsl");

/// 附加通道画的海面。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FarSea {
    /// 海面画在多高。
    pub height: f32,
    /// 一共有多大（平方格），浪的大小按它算。
    pub area: f32,
}

/// 一帧里不变的相机、光照和输出格式。
#[derive(Clone, Copy, Debug)]
pub struct FrameInputs {
    pub format: TextureFormat,
    /// 颜色是线性亮度（高档泛光路径）还是显示编码。
    pub linear: bool,
    /// 场景通道里颜色和深度的采样数。
    pub samples: u32,
    pub size: [u32; 2],
    /// 实际绘制用的视图投影矩阵，以 `eye` 为原点：乘之前先减去它。写进场景深度的必须用它，
    /// 离世界原点很远时深度才对得上。
    pub eye_proj: Mat4,
    pub eye: Vec3,
    /// 渲染原点（x、z，格）：`eye` 和场景里的位置都减过它。自己持有世界坐标数据的通道要照样减。
    pub origin: [i64; 2],
    /// 指向太阳的单位向量。
    pub sun: Vec3,
    /// 白天亮度，0 到 1。
    pub daylight: f32,
}

/// 一帧场景通道画完后能拿到的东西。[`FrameInputs`] 的字段可以直接取。
pub struct SceneInputs<'a> {
    pub frame: FrameInputs,
    /// 单采样的场景颜色，可作渲染目标叠加。
    pub color: &'a TextureView,
    /// 场景深度，采样数见 [`FrameInputs::samples`]。
    pub depth: &'a TextureView,
    /// 体素网格，通道的 [`SceneEffect::needs_grid`] 为真时才保证有。
    pub grid: Option<&'a VoxelGrid>,
}

impl Deref for SceneInputs<'_> {
    type Target = FrameInputs;

    fn deref(&self) -> &FrameInputs {
        &self.frame
    }
}

/// 最高档的几何贴图，都是绘制尺寸、单采样。格式见 `voxel/deferred.rs`。
pub struct GeometryInputs<'a> {
    pub frame: FrameInputs,
    pub depth: &'a TextureView,
    /// 显示空间的颜色，线性亮度取它的 2.2 次方。
    pub albedo: &'a TextureView,
    /// xy 折成正方形的法线，z 遮蔽。
    pub shape: &'a TextureView,
    /// 天光、方块光、发光、透光。
    pub light: &'a TextureView,
    /// 光滑度、金属。
    pub material: &'a TextureView,
    /// 太阳、月亮和天空这一刻各来多少光。打光、间接光和远景都用它，颜色才一致。
    pub daylight: &'a Daylight,
    /// 同 [`SceneInputs::grid`]。
    pub grid: Option<&'a VoxelGrid>,
    /// 天空加云的环境贴图（逐级抹糊），横竖排法见 `shaders/top/mirror.wgsl`。
    pub sky_mirror: &'a TextureView,
}

/// 水中倒影的相机：视点翻到水面底下，朝上看。
#[derive(Clone, Copy, Debug)]
pub struct MirrorView {
    /// 是第几张倒影，[`SceneEffect::draw_mirrored`] 按它认。
    pub index: usize,
    /// 以 `eye` 为原点。
    pub eye_proj: Mat4,
    pub eye: Vec3,
    /// 水面高度，只画高于它的部分。
    pub surface: f32,
    pub size: [u32; 2],
}

/// 附加通道的实现方。
pub trait SceneEffect {
    /// 要不要读体素网格。没人要读时渲染器不建它。
    fn needs_grid(&self) -> bool {
        false
    }

    /// 主通道之前：上传数据、做计算、备好 [`Self::draw`] 要的管线。
    fn prepare(
        &mut self,
        _device: &Device,
        _queue: &Queue,
        _encoder: &mut CommandEncoder,
        _frame: &FrameInputs,
    ) {
    }

    /// 几何贴图画完、打光之前，只有最高档会调用。间接光、灯影这类当帧要用的光照在这里算。
    fn light(
        &mut self,
        _device: &Device,
        _queue: &Queue,
        _encoder: &mut CommandEncoder,
        _geometry: &GeometryInputs<'_>,
    ) {
    }

    /// 本帧 [`Self::light`] 备好的间接受光贴图：绘制尺寸缩小整数倍（除完进上去）、`Rgba16Float`，rgb 是线性的间接受光
    /// （不含本表面颜色），a 是那个点沿视线方向的格数，0 表示没有。打光着色器按深度放大它。
    fn indirect(&self) -> Option<&TextureView> {
        None
    }

    /// [`Self::draw`] 画的海面有多高；没画海就是 `None`。这些像素给透过水面看见的颜色，
    /// a 写成 `-1 - 有几成像海`，波纹和倒影由最高档的水面通道补上。
    fn far_sea(&self) -> Option<FarSea> {
        None
    }

    /// 画进场景通道，在不透明物体之后、天空之前。可以写深度，之后的天空、水和雾会认它。
    /// 管线的颜色格式和采样数照 [`FrameInputs`]，深度格式是 [`DEPTH`](crate::DEPTH)，近处为 0。
    /// 绑定组和顶点缓冲不必还原。
    fn draw(&self, _pass: &mut RenderPass<'_>) {}

    /// 备好往这几张水中倒影上画的东西，在 [`Self::light`] 之后。返回有没有要画的。
    fn mirror(&mut self, _device: &Device, _queue: &Queue, _views: &[MirrorView]) -> bool {
        false
    }

    /// 画进第几张水中倒影，颜色和深度的格式同 [`Self::draw`]，单采样。
    fn draw_mirrored(&self, _pass: &mut RenderPass<'_>, _index: usize) {}

    /// 场景全部画完之后，往场景颜色上叠加。
    fn record(
        &mut self,
        _device: &Device,
        _queue: &Queue,
        _encoder: &mut CommandEncoder,
        _scene: &SceneInputs<'_>,
    ) {
    }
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
