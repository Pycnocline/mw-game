//! Reads resource-pack directories and builds the tile array source.
//! Packs are stacked: a later pack overrides an earlier one by block and by
//! texture name; anything missing everywhere shows the error checker.
use super::compose::{missing, Image};
use super::textures::TileSet;
use mw_scene::voxel::finishes::SHEET_PREFIXES;
use mw_scene::voxel::resource::{
    parse_blocks, parse_manifest, BlockLook, FaceLook, Manifest, Tint,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

/// Largest tile size whose layers are doubled for leaf clumps.
const MAX_DOUBLED: u32 = 32;

pub struct Pack {
    pub manifest: Manifest,
    blocks: BTreeMap<String, BlockLook>,
    textures: HashMap<String, Image>,
    colormaps: HashMap<String, Image>,
}

fn decode(path: &Path) -> Result<Image, String> {
    let file = fs::File::open(path).map_err(|e| format!("{}：{e}", path.display()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("{}：{e}", path.display()))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{}：{e}", path.display()))?;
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
        png::ColorType::Indexed => return Err(format!("{}：调色板图像未展开", path.display())),
    };
    Image::new(info.width, info.height, px)
        .ok_or_else(|| format!("{}：图像尺寸不符", path.display()))
}

fn pngs(dir: &Path) -> HashMap<String, Image> {
    pngs_named(dir, "")
}

/// Like [`pngs`], with `prefix` put in front of every texture name.
fn pngs_named(dir: &Path, prefix: &str) -> HashMap<String, Image> {
    let Ok(entries) = fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".png")?.to_owned();
            match decode(&path) {
                Ok(img) => Some((format!("{prefix}{name}"), img)),
                Err(msg) => {
                    eprintln!("材质包：跳过 {msg}");
                    None
                }
            }
        })
        .collect()
}

/// Names of the surface maps: `<tile>_m` next to a color tile `<tile>`.
fn surface_maps(tiles: &HashMap<String, Image>) -> HashSet<String> {
    tiles
        .keys()
        .filter(|name| {
            name.strip_suffix("_m")
                .is_some_and(|tile| tiles.contains_key(tile))
        })
        .cloned()
        .collect()
}

/// Reads one pack directory. The manifest is required. A pack without a block table is a
/// layer: it replaces textures and leaves the blocks to the packs below it.
pub fn load_dir(dir: &Path) -> Result<Pack, String> {
    let text = |f: &str| {
        fs::read_to_string(dir.join(f)).map_err(|e| format!("{}/{f}：{e}", dir.display()))
    };
    Ok(Pack {
        manifest: parse_manifest(&text("pack.json")?)?,
        blocks: if dir.join("blocks.json").is_file() {
            parse_blocks(&text("blocks.json")?)?
        } else {
            BTreeMap::new()
        },
        textures: {
            // Block textures by plain name, item icons as `item/<name>`.
            let mut all = pngs(&dir.join("textures/block"));
            // Surface maps are not color tiles; the renderer does not read them yet.
            let maps = surface_maps(&all);
            all.retain(|name, _| !maps.contains(name));
            all.extend(pngs_named(&dir.join("textures/item"), "item/"));
            all
        },
        colormaps: pngs(&dir.join("colormaps")),
    })
}

/// Packs in override order, the last one wins.
pub struct PackStack {
    packs: Vec<Pack>,
}

impl PackStack {
    pub fn new(packs: Vec<Pack>) -> Self {
        Self { packs }
    }

    pub fn block(&self, name: &str) -> Option<&BlockLook> {
        self.packs.iter().rev().find_map(|p| p.blocks.get(name))
    }

    pub fn texture(&self, name: &str) -> Option<&Image> {
        self.packs.iter().rev().find_map(|p| p.textures.get(name))
    }

    pub fn colormap(&self, name: &str) -> Option<&Image> {
        self.packs.iter().rev().find_map(|p| p.colormaps.get(name))
    }

    /// Layer size: the largest tile size in the stack, smaller packs are scaled
    /// up to it. Leaf clumps and grass cover 2x2 blocks, so with them a small-tile stack
    /// doubles its layers and every texel keeps the same size in the world.
    pub fn tile_size(&self) -> u32 {
        let base = self.base_size();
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

    fn base_size(&self) -> u32 {
        self.packs
            .iter()
            .map(|p| p.manifest.tile_size)
            .max()
            .unwrap_or(16)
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

    fn layer(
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

    fn look_layer(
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

    /// One layer per texture slot used by `blocks` (name and six face slots).
    /// Unclaimed slots and failures get the error checker; each problem is
    /// returned once as a message for the log. Tints sample `climate`
    /// (temperature, humidity), a single point until biome data reaches meshes.
    pub fn build_tiles(
        &self,
        blocks: &[(String, [u16; 6])],
        climate: (f32, f32),
    ) -> (TileSet, Vec<String>) {
        self.build_tiles_named(blocks, &[], climate)
    }

    /// Like [`Self::build_tiles`], plus slots that name a pack texture directly
    /// (slot, texture name). Multi-box models use these: each box face names
    /// its own texture and takes no tint.
    pub fn build_tiles_named(
        &self,
        blocks: &[(String, [u16; 6])],
        named: &[(u16, String)],
        climate: (f32, f32),
    ) -> (TileSet, Vec<String>) {
        let size = self.tile_size();
        let count = blocks
            .iter()
            .flat_map(|b| b.1)
            .chain(named.iter().map(|n| n.0))
            .max()
            .map_or(1, |m| m as usize + 1);
        let mut layers: Vec<Option<Image>> = vec![None; count];
        let mut log = vec![];
        for (name, slots) in blocks {
            for (face, &slot) in slots.iter().enumerate() {
                if layers[slot as usize].is_none() {
                    layers[slot as usize] = Some(self.layer(name, face, size, climate, &mut log));
                }
            }
        }
        for (slot, name) in named {
            if layers[*slot as usize].is_some() {
                continue;
            }
            let sheet = SHEET_PREFIXES.into_iter().find_map(|p| {
                let block = name.strip_prefix(p)?;
                Some((block, self.block(block)?.sheet(p)?))
            });
            if let Some((block, look)) = sheet {
                layers[*slot as usize] =
                    Some(self.look_layer(block, look, size, climate, &mut log));
                continue;
            }
            let found = self.texture(name).map(|i| i.first_frame().resized(size));
            if found.is_none() {
                log.push(format!("找不到贴图 {name}"));
            }
            layers[*slot as usize] = Some(found.unwrap_or_else(|| missing(size)));
        }
        log.sort();
        log.dedup();
        let layers = layers
            .into_iter()
            .map(|l| l.unwrap_or_else(|| missing(size)).px)
            .collect();
        (TileSet { size, layers }, log)
    }
}
