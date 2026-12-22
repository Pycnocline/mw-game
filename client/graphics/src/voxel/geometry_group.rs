//! 打光通道第 1 组的绑定：几何贴图、深度和间接受光。
use wgpu::*;

/// 深度和间接受光的绑定编号，排在各层之后。
const DEPTH_BINDING: u32 = super::deferred::LAYERS.len() as u32;
const INDIRECT_BINDING: u32 = DEPTH_BINDING + 1;

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, sample_type| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let plain = TextureSampleType::Float { filterable: false };
    let mut entries: Vec<_> = (0..DEPTH_BINDING).map(|i| entry(i, plain)).collect();
    entries.push(entry(DEPTH_BINDING, TextureSampleType::Depth));
    entries.push(entry(INDIRECT_BINDING, plain));
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("geometry layers"),
        entries: &entries,
    })
}

/// 没有间接光通道时绑的 1×1 全零贴图。
pub(super) fn no_indirect(device: &Device) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("no indirect light"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// `views` 依次是各层和深度。
pub(super) fn group(
    device: &Device,
    layout: &BindGroupLayout,
    views: &[TextureView],
    indirect: &TextureView,
) -> BindGroup {
    let entries: Vec<_> = views
        .iter()
        .chain([indirect])
        .enumerate()
        .map(|(i, view)| BindGroupEntry {
            binding: i as u32,
            resource: BindingResource::TextureView(view),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("geometry layers"),
        layout,
        entries: &entries,
    })
}
