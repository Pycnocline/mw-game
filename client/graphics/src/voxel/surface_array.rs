//! 材质图在显存里的两张纹理数组，层号与颜色数组相同，只有最高档建。
use super::pack::ShaderPack;
use super::surface::{mips, Surface, SurfaceMips};
use super::textures::{TileArray, TileSet};
use wgpu::*;

/// 一次算好并上传多少层。
const BATCH: usize = 128;

/// 建数组要用的数据：有材质图的层还记着颜色图的透明度，其余只有几个数。
struct SurfaceStore {
    size: u32,
    layers: Vec<(Surface, Vec<u8>)>,
}

/// 最高档的贴图绑定组。第一次用到时才上传材质，之后留着，来回换档不用重传。
pub(super) struct Surfaces {
    store: SurfaceStore,
    tiles: TileArray,
    group: Option<BindGroup>,
}

impl Surfaces {
    pub fn new(set: &TileSet, tiles: TileArray) -> Self {
        Self {
            store: SurfaceStore::new(set),
            tiles,
            group: None,
        }
    }

    /// 还没上传时上传。显存不够时返回原因，什么都不留。
    fn load(
        &mut self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
    ) -> Result<(), String> {
        if self.group.is_some() {
            return Ok(());
        }
        // 先确认两张纹理都建成了，再花时间算像素。
        let textures = guarded(device, || [(); 2].map(|()| self.store.texture(device)))?;
        let store = &self.store;
        let made = guarded(device, || {
            store.bind(device, queue, layout, &self.tiles, textures)
        })?;
        self.group = Some(made);
        Ok(())
    }

    pub fn group(&self) -> Option<&BindGroup> {
        self.group.as_ref()
    }
}

/// 建显存资源，显存不够时返回原因。建失败的资源接着用会再报一次用法错误，也在这里接住，
/// 否则程序会直接退出。
pub(crate) fn guarded<T>(device: &Device, make: impl FnOnce() -> T) -> Result<T, String> {
    let misuse = device.push_error_scope(ErrorFilter::Validation);
    let memory = device.push_error_scope(ErrorFilter::OutOfMemory);
    let made = make();
    let memory = pollster::block_on(memory.pop());
    let misuse = pollster::block_on(misuse.pop());
    match memory.or(misuse) {
        Some(e) => Err(e.to_string()),
        None => Ok(made),
    }
}

impl super::VoxelRenderer {
    /// `pack` 要读材质图时，确保已经上传。
    pub(super) fn load_surfaces(
        &mut self,
        device: &Device,
        pack: &ShaderPack,
    ) -> Result<(), String> {
        if !pack.caps().deferred {
            return Ok(());
        }
        let layout = &self.layouts.surfaced;
        self.surfaces.load(device, &self.queue, layout)
    }
}

/// 绑定布局：颜色数组、采样器、材质数组、细节数组。
pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let array = |binding| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    };
    let sampler = BindGroupLayoutEntry {
        binding: 1,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Sampler(SamplerBindingType::Filtering),
        count: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("tiles with surfaces"),
        entries: &[array(0), sampler, array(2), array(3)],
    })
}

impl SurfaceStore {
    fn new(set: &TileSet) -> Self {
        let plain = Surface::default();
        let layers = set
            .layers
            .iter()
            .enumerate()
            .map(|(i, pixels)| {
                let surface = set.surfaces.get(i).unwrap_or(&plain).clone();
                let cover = if surface.map.is_empty() {
                    Vec::new()
                } else {
                    pixels.iter().skip(3).step_by(4).copied().collect()
                };
                (surface, cover)
            })
            .collect();
        Self {
            size: set.size,
            layers,
        }
    }

    /// 算出各级像素并上传，返回颜色和材质合在一起的绑定组。
    fn bind(
        &self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        tiles: &TileArray,
        [material, detail]: [Texture; 2],
    ) -> BindGroup {
        for (k, batch) in self.layers.chunks(BATCH).enumerate() {
            for (i, made) in self.compute(batch).into_iter().enumerate() {
                let layer = (k * BATCH + i) as u32;
                self.upload(queue, &material, layer, &made.material);
                self.upload(queue, &detail, layer, &made.detail);
            }
            // 每批提交一次，中转内存不会攒到整个包那么大。
            queue.submit([]);
        }
        let [material, detail] = [material, detail].map(|t| {
            t.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                ..Default::default()
            })
        });
        let texture = |binding, view| BindGroupEntry {
            binding,
            resource: BindingResource::TextureView(view),
        };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("tiles with surfaces"),
            layout,
            entries: &[
                texture(0, &tiles.view),
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&tiles.sampler),
                },
                texture(2, &material),
                texture(3, &detail),
            ],
        })
    }

    /// 一批层的各级像素，分给几个线程算。
    fn compute(&self, batch: &[(Surface, Vec<u8>)]) -> Vec<SurfaceMips> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let share = batch.len().div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            let workers: Vec<_> = batch
                .chunks(share)
                .map(|part| {
                    scope.spawn(move || {
                        let made = part.iter().map(|(s, cover)| mips(s, cover, self.size));
                        made.collect::<Vec<_>>()
                    })
                })
                .collect();
            let done = workers
                .into_iter()
                .map(|w| w.join().expect("材质图计算线程"));
            done.flatten().collect()
        })
    }

    fn texture(&self, device: &Device) -> Texture {
        device.create_texture(&TextureDescriptor {
            label: Some("surfaces"),
            size: Extent3d {
                width: self.size,
                height: self.size,
                depth_or_array_layers: self.layers.len() as u32,
            },
            mip_level_count: self.size.ilog2() + 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn upload(&self, queue: &Queue, texture: &Texture, layer: u32, levels: &[Vec<u8>]) {
        for (mip_level, data) in levels.iter().enumerate() {
            let side = (self.size >> mip_level).max(1);
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture,
                    mip_level: mip_level as u32,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}
