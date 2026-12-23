//! 打光通道第 1 组的绑定：几何贴图、深度、间接受光，倒影步进要读的体素网格与贴图，和倒影里会动的模型。
use super::layers::PAGES;
use super::textures::{array_view, page, TileArray};
use crate::grid::VoxelGrid;
use wgpu::*;

/// 深度和间接受光的绑定编号，排在各层之后。
const DEPTH_BINDING: u32 = super::deferred::LAYERS.len() as u32;
const INDIRECT_BINDING: u32 = DEPTH_BINDING + 1;
/// 步进参数、槽位、格子、材质，然后是两页颜色和采样器。
const TRACED_BINDING: u32 = INDIRECT_BINDING + 1;
/// 不步进时绑的空缓冲有多大：放得下每种数组的一项。
const EMPTY: u64 = 64;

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
    let traced = |i, ty| BindGroupLayoutEntry {
        binding: TRACED_BINDING + i,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let color = BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2Array,
        multisampled: false,
    };
    entries.push(traced(0, buffer(BufferBindingType::Uniform)));
    let read = BufferBindingType::Storage { read_only: true };
    entries.extend((1..4).map(|i| traced(i, buffer(read))));
    entries.extend((4..4 + PAGES as u32).map(|i| traced(i, color)));
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    entries.push(traced(4 + PAGES as u32, sampler));
    entries.push(super::movers::entry());
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("geometry layers"),
        entries: &entries,
    })
}

/// 没有间接光通道时绑的 1×1 全零贴图。
fn no_indirect(device: &Device) -> TextureView {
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

/// 倒影步进要绑的东西。
pub(super) struct Traced {
    /// 参数、槽位、格子、材质。
    buffers: [Buffer; 4],
    pages: [TextureView; PAGES],
    sampler: Sampler,
    movers: Buffer,
}

impl Traced {
    pub fn new(grid: &VoxelGrid, tiles: &TileArray, movers: &Buffer) -> Self {
        let buffers = [grid.tracing(), grid.slots(), grid.cells(), grid.materials()];
        Self {
            buffers: buffers.map(Buffer::clone),
            pages: tiles.views.clone(),
            sampler: tiles.sampler.clone(),
            movers: movers.clone(),
        }
    }

    /// 没有网格时的空绑定：步数为 0。
    fn nothing(device: &Device) -> Self {
        let empty = device.create_buffer(&BufferDescriptor {
            label: Some("no voxel grid"),
            size: EMPTY,
            usage: BufferUsages::UNIFORM | BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let blank = array_view(&page(device, "no tiles", 1, 0));
        Self {
            buffers: [(); 4].map(|()| empty.clone()),
            pages: [(); PAGES].map(|()| blank.clone()),
            sampler: device.create_sampler(&SamplerDescriptor::default()),
            movers: empty,
        }
    }
}

/// `views` 依次是各层和深度。没有间接受光或网格的传 `None`。
pub(super) fn group(
    device: &Device,
    layout: &BindGroupLayout,
    views: &[TextureView],
    indirect: Option<&TextureView>,
    traced: Option<&Traced>,
) -> BindGroup {
    let dark = indirect.is_none().then(|| no_indirect(device));
    let nothing = traced.is_none().then(|| Traced::nothing(device));
    let mut resources: Vec<_> = views
        .iter()
        .chain(indirect.or(dark.as_ref()))
        .map(BindingResource::TextureView)
        .collect();
    if let Some(t) = traced.or(nothing.as_ref()) {
        resources.extend(t.buffers.iter().map(Buffer::as_entire_binding));
        resources.extend(t.pages.iter().map(BindingResource::TextureView));
        resources.push(BindingResource::Sampler(&t.sampler));
        resources.push(t.movers.as_entire_binding());
    }
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("geometry layers"),
        layout,
        entries: &entries,
    })
}

impl super::VoxelRenderer {
    /// 几何贴图的绑定组，带上这一帧的间接受光贴图和体素网格；都没有时用建好的那一份。
    pub(super) fn read_geometry(
        &self,
        device: &Device,
        indirect: Option<&TextureView>,
        grid: Option<&VoxelGrid>,
    ) -> Option<BindGroup> {
        let views = &self.geometry.as_ref()?.views;
        (indirect.is_some() || grid.is_some()).then(|| {
            let traced = grid.map(|g| self.surfaces.traced(g, self.movers.buffer()));
            group(
                device,
                &self.layouts.geometry,
                views,
                indirect,
                traced.as_ref(),
            )
        })
    }
}
