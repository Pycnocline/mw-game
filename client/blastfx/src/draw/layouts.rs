//! 画面着色器两个绑定组的布局，和 `scene.wgsl` 开头一致。
use wgpu::*;

fn picture(
    binding: u32,
    view_dimension: TextureViewDimension,
    sample_type: TextureSampleType,
) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn other(binding: u32, visibility: ShaderStages, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

/// 场的一组，屏幕贴图的一组。
pub fn layouts(device: &Device) -> [BindGroupLayout; 2] {
    let (soft, hard) = (
        TextureSampleType::Float { filterable: true },
        TextureSampleType::Float { filterable: false },
    );
    let (deep, flat) = (TextureViewDimension::D3, TextureViewDimension::D2);
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    let eye = ShaderStages::FRAGMENT;
    let field = [
        other(
            0,
            ShaderStages::VERTEX_FRAGMENT,
            buffer(BufferBindingType::Uniform),
        ),
        picture(1, deep, soft),
        picture(2, deep, soft),
        picture(3, deep, hard),
        picture(4, deep, soft),
        other(5, eye, sampler),
        other(6, eye, sampler),
        picture(7, deep, hard),
        other(
            8,
            eye,
            buffer(BufferBindingType::Storage { read_only: true }),
        ),
    ];
    let screen = [
        picture(0, flat, TextureSampleType::Depth),
        picture(1, flat, hard),
        picture(2, flat, hard),
        picture(3, flat, hard),
    ];
    [("blast field", &field[..]), ("blast screen", &screen[..])].map(|(label, entries)| {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some(label),
            entries,
        })
    })
}

/// 按先后顺序绑上全部资源。
pub fn bind<const N: usize>(
    device: &Device,
    layout: &BindGroupLayout,
    all: [BindingResource<'_>; N],
) -> BindGroup {
    let entries: Vec<_> = (0..)
        .zip(all)
        .map(|(binding, resource)| BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("blast"),
        layout,
        entries: &entries,
    })
}
