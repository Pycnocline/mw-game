//! 场景绘制用的贴图。三种路径：直接画到窗口；按比例缩小再放大；为时域超分准备整套输入。
use crate::pipeline::{Output, DEPTH};
use wgpu::*;

/// 时域超分输入输出的颜色格式。
pub const WIDE: TextureFormat = TextureFormat::Rgba16Float;
/// 运动信息，单位是整幅画面的宽高。
pub const MOTION: TextureFormat = TextureFormat::Rg16Float;
/// 反应遮罩：值越大越不信任历史。
pub const REACTIVE: TextureFormat = TextureFormat::R8Unorm;

/// 建一张能画的贴图；`extra` 是绘制之外的用途。
pub fn texture(
    device: &Device,
    label: &str,
    size: [u32; 2],
    output: Output,
    extra: TextureUsages,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: output.samples,
        dimension: TextureDimension::D2,
        format: output.format,
        usage: TextureUsages::RENDER_ATTACHMENT | extra,
        view_formats: &[],
    })
}

/// 只有离线工具需要把运动、反应遮罩、曝光和超分结果拷回。
pub(crate) fn readable(usage: TextureUsages) -> TextureUsages {
    if cfg!(feature = "training-capture") {
        usage | TextureUsages::COPY_SRC
    } else {
        usage
    }
}

/// 贴图和它的默认视图。
pub struct Image {
    pub texture: Texture,
    pub view: TextureView,
}

impl Image {
    fn new(device: &Device, label: &str, size: [u32; 2], output: Output) -> Self {
        Self::with(
            device,
            label,
            size,
            output,
            readable(TextureUsages::TEXTURE_BINDING),
        )
    }

    pub fn with(
        device: &Device,
        label: &str,
        size: [u32; 2],
        output: Output,
        extra: TextureUsages,
    ) -> Self {
        let texture = texture(device, label, size, output, extra);
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }
}

/// 只有时域超分才要的贴图。
pub struct TemporalImages {
    pub motion: Image,
    pub reactive: Image,
    /// 窗口尺寸的结果。
    pub result: Image,
}

/// 一组配套的场景贴图。
pub struct Targets {
    /// 窗口尺寸。
    pub display: [u32; 2],
    /// 实际绘制尺寸。
    pub render: [u32; 2],
    /// 多重采样颜色；单采样时没有。
    pub color: Option<TextureView>,
    pub depth: Image,
    /// 单采样的场景颜色；直接画到窗口时没有。
    pub scene: Option<Image>,
    pub temporal: Option<TemporalImages>,
}

impl Targets {
    /// `linear` 表示场景写线性亮度，要先进中间画面再做后处理。
    pub fn new(
        device: &Device,
        display: [u32; 2],
        scale: f32,
        output: Output,
        temporal: bool,
        linear: bool,
    ) -> Self {
        let render = scaled(display, scale);
        let single = |format| Output { format, samples: 1 };
        let depth = Output {
            format: DEPTH,
            samples: output.samples,
        };
        // 最高档的水面要复制一份画水之前的颜色和深度。
        let read = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
        Self {
            display,
            render,
            color: (output.samples > 1).then(|| {
                texture(
                    device,
                    "scene samples",
                    render,
                    output,
                    TextureUsages::empty(),
                )
                .create_view(&Default::default())
            }),
            // 超分的运动通道和高档光柱都要读深度；读不读由通道的 StoreOp 决定。
            depth: Image::with(device, "scene depth", render, depth, read),
            scene: (temporal || linear || render != display)
                .then(|| Image::with(device, "scene", render, single(output.format), read)),
            temporal: temporal.then(|| TemporalImages {
                motion: Image::new(device, "motion", render, single(MOTION)),
                reactive: Image::new(device, "reactive", render, single(REACTIVE)),
                result: Image::with(
                    device,
                    "upscaled",
                    display,
                    single(WIDE),
                    readable(TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING),
                ),
            }),
        }
    }
}

/// 按比例缩小后的尺寸，至少 2 像素。比例为 1 时与窗口完全相同。
pub fn scaled(display: [u32; 2], scale: f32) -> [u32; 2] {
    display.map(|v| ((v as f32 * scale).round() as u32).clamp(v.min(2), v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_rounds_and_never_collapses() {
        assert_eq!(scaled([1921, 1081], 1.), [1921, 1081]);
        assert_eq!(scaled([1920, 1080], 0.5), [960, 540]);
        assert_eq!(scaled([3, 1], 0.33), [2, 1]);
    }
}
