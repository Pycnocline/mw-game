//! 体素渲染器初始化：去重并上传贴图数组、编译着色器包与按需回退到内置基础档。

use super::arena::Arena;
use super::chunk_table::ChunkTable;
use super::dynamic::DynamicRing;
use super::gpu_buf::GrowBuffer;
use super::indirect::IndirectBuffers;
use super::pack::ShaderPack;
use super::textures::TileSet;
use super::*;

impl VoxelRenderer {
    /// 参考图会从路径起点重放，不能沿用上一遍末尾的阴影锚点或天空查询。
    #[cfg(feature = "training-capture")]
    pub(crate) fn reset_capture(&mut self, device: &Device) {
        self.casters.iter_mut().for_each(|c| c.cache.reset());
        self.sky_probe = sky_probe::SkyProbe::new(device);
    }

    /// Builds pipelines from `pack`. A pack that fails validation is replaced
    /// by the built-in baseline, and the reason is returned in the log line.
    pub fn new(
        device: &Device,
        queue: &Queue,
        output: Output,
        mdi: bool,
        tiles: &TileSet,
        pack: &ShaderPack,
    ) -> Result<Self, String> {
        let per_page = (device.limits().max_texture_array_layers as usize).min(layers::PAGE);
        let limit = per_page * layers::PAGES;
        let layers = layers::dedupe(tiles, limit);
        if layers.dropped > 0 {
            eprintln!(
                "贴图超过显卡能装的 {limit} 层：{} 张不同的图画成缺失贴图",
                layers.dropped
            );
        }
        let tiles = &layers.set;
        let indices = quads::index_buffer(device);
        let mut fallback = None;
        let built = match pipelines::build(device, queue, output, (tiles, per_page), pack) {
            Err(e)
                if pack.tier != pack::Tier::Baseline
                    || pack.origin != ShaderPack::builtin().origin =>
            {
                fallback = Some(format!(
                    "着色器包 {} 不可用，改用内置基础档：{e}",
                    pack.origin
                ));
                let builtin = ShaderPack::builtin();
                (
                    pipelines::build(device, queue, output, (tiles, per_page), &builtin)?,
                    builtin,
                )
            }
            other => (other?, pack.clone()),
        };
        let (b, used) = built;
        let origin_usage = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let mut made = Self {
            surfaces: surface_array::Surfaces::new(tiles, b.tiles, per_page),
            layouts: b.layouts,
            pipelines: b.pipelines,
            wide: None,
            use_wide: false,
            globals: b.globals,
            globals_now: bytemuck::Zeroable::zeroed(),
            lens: b.lens,
            heavens: b.heavens,
            geometry: None,
            water: water::Wet::default(),
            clear: None,
            clear_failed: false,
            origins: GrowBuffer::from_existing(
                b.origins,
                ORIGIN_BYTES * INITIAL_DRAWN_CAP as u64,
                "chunk origins",
                origin_usage,
            ),
            origin_layout: b.origin_layout,
            casters: shadow_layer::ShadowLayer::pair(device, mdi),
            dynamic_origin_group: b.dynamic_origin_group,
            dynamic: DynamicRing::new(device),
            unseen: DynamicRing::new(device),
            movers: movers::Movers::new(device),
            parts: parts::Parts::new(device),
            layers: layers.table.paged(per_page),
            groups: b.groups,
            shadow: b.shadow,
            shadow_on: false,
            chunks: ChunkTable::default(),
            spaces: spaces::Spaces::new(b.rest),
            arena: Arena::new("opaque vertex page", indices.clone()),
            translucent_arena: Arena::new("translucent vertex page", indices),
            queue: queue.clone(),
            selection: select::Selection::default(),
            indirect: mdi.then(|| IndirectBuffers::new(device)),
            last_stats: VoxelStats::default(),
            prepare_times: Default::default(),
            fog: [90., 150.],
            hand_lamp: [0.; 4],
            sky_override: None,
            cloud_clock: Default::default(),
            rain: rain::Rain::default(),
            energy: Default::default(),
            plumes: Default::default(),
            particles: Default::default(),
            crack: Default::default(),
            sky_probe: sky_probe::SkyProbe::new(device),
            pack_origin: used.origin.clone(),
            origin: Default::default(),
            pack: used,
            effects: effects::Effects::ALL,
            fallback,
        };
        let pack = made.pack.clone();
        if let Err(e) = made.load_surfaces(device, &pack) {
            made.fallback = Some(format!("显存装不下材质图，改用内置基础档：{e}"));
            made.set_pack(device, output, &ShaderPack::builtin())?;
        }
        Ok(made)
    }
}
