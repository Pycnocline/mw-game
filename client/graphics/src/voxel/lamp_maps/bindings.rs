//! 灯影的绑定布局：画一面阴影图时用的，和打光时读的那一组。
use wgpu::*;

#[derive(Clone)]
pub(in crate::voxel) struct Layout {
    pub(super) face: BindGroupLayout,
    pub maps: BindGroupLayout,
    pub cast: PipelineLayout,
}

impl Layout {
    pub fn new(
        device: &Device,
        globals: &BindGroupLayout,
        tiles: &BindGroupLayout,
        origins: &BindGroupLayout,
    ) -> Self {
        let uniform = |dynamic, visibility| BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let group = |label, entries: &[_]| {
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let face = group("lamp face", &[uniform(true, ShaderStages::VERTEX)]);
        let maps = group(
            "lamp maps",
            &[
                uniform(false, ShaderStages::FRAGMENT),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        );
        let cast = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("lamp shadow"),
            bind_group_layouts: &[Some(globals), Some(tiles), Some(origins), Some(&face)],
            immediate_size: 0,
        });
        Self { face, maps, cast }
    }
}

/// 灯的表、灯影图和阳光染色图。
pub(super) fn bind(
    device: &Device,
    layout: &BindGroupLayout,
    (lamps, maps, stained): (&Buffer, &TextureView, &Buffer),
) -> BindGroup {
    let resources = [
        lamps.as_entire_binding(),
        BindingResource::TextureView(maps),
        stained.as_entire_binding(),
    ];
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("lamp maps"),
        layout,
        entries: &entries,
    })
}
