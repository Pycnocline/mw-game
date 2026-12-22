//! Reads resource-pack directories and builds the tile array source.
//! Packs are stacked: a later pack overrides an earlier one by block and by
//! texture name; anything missing everywhere shows the error checker.
use super::compose::{missing, Image};
use mw_scene::voxel::resource::{
    parse_blocks, parse_manifest, BlockLook, FaceLook, Manifest, Tint,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// Largest tile size whose layers are doubled for leaf clumps.
const MAX_DOUBLED: u32 = 32;

/// Most threads that decode textures at once, and the fewest files worth a thread of their own.
const MAX_DECODERS: usize = 8;
const MIN_SHARE: usize = 32;

pub struct Pack {
    pub manifest: Manifest,
    blocks: BTreeMap<String, BlockLook>,
    textures: HashMap<String, Image>,
    /// Surface maps by the name of their color texture.
    surfaces: HashMap<String, Image>,
    colormaps: HashMap<String, Image>,
}

fn decode(path: &Path) -> Result<Image, String> {
    let err = |e: String| format!("{}：{e}", path.display());
    let file = fs::File::open(path).map_err(|e| err(e.to_string()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| err(e.to_string()))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| err(e.to_string()))?;
    let data = &buf[..info.buffer_size()];
    let px: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(err("调色板图像未展开".into())),
    };
    Image::new(info.width, info.height, px).ok_or_else(|| err("图像尺寸不符".into()))
}

fn pngs_named(dir: &Path, prefix: &str) -> HashMap<String, Image> {
    let Ok(entries) = fs::read_dir(dir) else {
        return HashMap::new();
    };
    let files: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".png")?;
            Some((format!("{prefix}{name}"), path))
        })
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    decode_all(files, threads.min(MAX_DECODERS))
}

/// Decodes `files` on up to `threads` threads. A file that does not decode is left out.
/// The result and the order of the reports do not depend on the thread count.
pub(super) fn decode_all(files: Vec<(String, PathBuf)>, threads: usize) -> HashMap<String, Image> {
    let per_thread = files.len().div_ceil(threads.max(1)).max(MIN_SHARE);
    let run = |share: &[(String, PathBuf)]| -> Vec<Result<Image, String>> {
        share.iter().map(|(_, path)| decode(path)).collect()
    };
    let decoded: Vec<Result<Image, String>> = if files.len() <= per_thread {
        run(&files)
    } else {
        std::thread::scope(|scope| {
            let workers: Vec<_> = files
                .chunks(per_thread)
                .map(|share| scope.spawn(move || run(share)))
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        })
    };
    files
        .into_iter()
        .zip(decoded)
        .filter_map(|((name, _), image)| match image {
            Ok(image) => Some((name, image)),
            Err(msg) => {
                eprintln!("材质包：跳过 {msg}");
                None
            }
        })
        .collect()
}

/// Takes the surface maps out of `tiles`: `<tile>_m` next to a color tile `<tile>` of the same size.
fn take_surfaces(tiles: &mut HashMap<String, Image>) -> HashMap<String, Image> {
    let names: Vec<String> = tiles
        .keys()
        .filter_map(|name| name.strip_suffix("_m"))
        .filter(|tile| tiles.contains_key(*tile))
        .map(str::to_owned)
        .collect();
    names
        .into_iter()
        .filter_map(|tile| {
            let map = tiles.remove(&format!("{tile}_m"))?;
            let colour = &tiles[&tile];
            if (map.width, map.height) == (colour.width, colour.height) {
                return Some((tile, map));
            }
            eprintln!("材质包：{tile}_m 与颜色贴图尺寸不同，不使用");
            None
        })
        .collect()
}

/// Reads one pack directory. The manifest is required. A pack without a block table is a
/// layer: it replaces textures and leaves the blocks to the packs below it.
pub fn load_dir(dir: &Path) -> Result<Pack, String> {
    let text = |f: &str| {
        fs::read_to_string(dir.join(f)).map_err(|e| format!("{}/{f}：{e}", dir.display()))
    };
    // Block textures by plain name, item icons as `item/<name>`.
    let mut textures = pngs_named(&dir.join("textures/block"), "");
    let surfaces = take_surfaces(&mut textures);
    textures.extend(pngs_named(&dir.join("textures/item"), "item/"));
    Ok(Pack {
        manifest: parse_manifest(&text("pack.json")?)?,
        blocks: if dir.join("blocks.json").is_file() {
            parse_blocks(&text("blocks.json")?)?
        } else {
            BTreeMap::new()
        },
        textures,
        surfaces,
        colormaps: pngs_named(&dir.join("colormaps"), ""),
    })
}

/// Packs in override order, the last one wins.
pub struct PackStack {
    packs: Vec<Pack>,
    default_pack: Option<Pack>,
}

impl PackStack {
    pub fn new(packs: Vec<Pack>) -> Self {
        Self {
            packs,
            default_pack: None,
        }
    }

    /// 内置默认包：玩家包缺少 `item/` 图标时回退到这里。
    pub fn with_default_pack(mut self, pack: Pack) -> Self {
        self.default_pack = Some(pack);
        self
    }

    pub fn block(&self, name: &str) -> Option<&BlockLook> {
        self.packs.iter().rev().find_map(|p| p.blocks.get(name))
    }

    pub fn texture(&self, name: &str) -> Option<&Image> {
        let hit = self.packs.iter().rev().find_map(|p| p.textures.get(name));
        hit.or_else(|| {
            self.default_pack
                .as_ref()
                .filter(|_| name.starts_with("item/"))?
                .textures
                .get(name)
        })
    }

    /// The surface map drawn for the color texture in use. A pack that replaces the color
    /// alone does not get the map of a pack below it.
    pub fn surface(&self, name: &str) -> Option<&Image> {
        let owner = self
            .packs
            .iter()
            .rev()
            .find(|p| p.textures.contains_key(name));
        owner?.surfaces.get(name)
    }

    /// Every block that is in effect.
    pub(super) fn looks(&self) -> impl Iterator<Item = &BlockLook> {
        let names: BTreeSet<&String> = self.packs.iter().flat_map(|p| p.blocks.keys()).collect();
        names.into_iter().filter_map(|n| self.block(n))
    }

    pub fn colormap(&self, name: &str) -> Option<&Image> {
        self.packs.iter().rev().find_map(|p| p.colormaps.get(name))
    }

    /// Layer size: the largest tile size in the stack, smaller packs are scaled
    /// up to it. Leaf clumps and grass cover 2x2 blocks, so with them a small-tile stack
    /// doubles its layers and every texel keeps the same size in the world.
    pub fn tile_size(&self) -> u32 {
        let base = self
            .packs
            .iter()
            .map(|p| p.manifest.tile_size)
            .max()
            .unwrap_or(16);
        let clumps = self
            .packs
            .iter()
            .any(|p| p.blocks.values().any(BlockLook::has_sheet));
        if clumps && base <= MAX_DOUBLED {
            base * 2
        } else {
            base
        }
    }

    fn tint(&self, tint: Tint, climate: (f32, f32)) -> [u8; 3] {
        let key = match tint {
            Tint::Grass => "grass",
            Tint::Foliage => "foliage",
            Tint::Water => "water",
        };
        match (self.colormap(key), tint) {
            (Some(map), _) => map.sample_climate(climate.0, climate.1),
            (None, Tint::Water) => [70, 120, 200],
            (None, _) => [255, 255, 255],
        }
    }

    /// The finished image of one block face, tint and overlay included. `None` when the block
    /// or its texture is missing.
    pub fn face_image(
        &self,
        block: &str,
        face: usize,
        size: u32,
        climate: (f32, f32),
    ) -> Option<Image> {
        let look = self.block(block)?.face(face)?;
        self.texture(&look.texture)?;
        Some(self.look_layer(block, &look, size, climate, &mut vec![]))
    }

    pub(super) fn layer(
        &self,
        block: &str,
        face: usize,
        size: u32,
        climate: (f32, f32),
        log: &mut Vec<String>,
    ) -> Image {
        let Some(look) = self.block(block).and_then(|b| b.face(face)) else {
            log.push(format!("{block} 第 {face} 面没有贴图定义"));
            return missing(size);
        };
        self.look_layer(block, &look, size, climate, log)
    }

    pub(super) fn look_layer(
        &self,
        block: &str,
        look: &FaceLook,
        size: u32,
        climate: (f32, f32),
        log: &mut Vec<String>,
    ) -> Image {
        let fetch = |name: &str, log: &mut Vec<String>| {
            let img = self.texture(name).map(|i| i.first_frame().resized(size));
            if img.is_none() {
                log.push(format!("找不到贴图 {name}（{block}）"));
            }
            img
        };
        let Some(mut base) = fetch(&look.texture, log) else {
            return missing(size);
        };
        if let Some(t) = look.tint {
            base = base.tinted(self.tint(t, climate));
        }
        if let Some(over) = look.overlay.as_deref().and_then(|n| fetch(n, log)) {
            let over = match look.overlay_tint {
                Some(t) => over.tinted(self.tint(t, climate)),
                None => over,
            };
            base = base.overlaid(&over);
        }
        base
    }
}
