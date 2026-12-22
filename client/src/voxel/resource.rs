//! Resource-pack metadata (format v1): manifest and block looks.
//! Pure parsing; reading files and decoding images happens in the backend.
use super::glow::{self, Glow};
use crate::voxel::finishes::{CoverLook, PetalLook, TallLook};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const FORMAT_VERSION: u32 = 1;
pub const TILE_SIZES: [u32; 4] = [16, 32, 64, 128];

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Manifest {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub tile_size: u32,
}

pub fn parse_manifest(json: &str) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_str(json).map_err(|e| format!("pack.json：{e}"))?;
    if m.format_version > FORMAT_VERSION {
        return Err(format!(
            "材质包格式 {} 高于支持的 {FORMAT_VERSION}",
            m.format_version
        ));
    }
    if !TILE_SIZES.contains(&m.tile_size) {
        return Err(format!("tile_size {} 不在 {TILE_SIZES:?} 中", m.tile_size));
    }
    Ok(m)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Tint {
    Grass,
    Foliage,
    Water,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Render {
    #[default]
    Opaque,
    Cutout,
    Translucent,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum FaceSpec {
    Name(String),
    Detail(FaceLook),
}

/// How one face looks: a base texture, an optional overlay, optional tints.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct FaceLook {
    pub texture: String,
    pub overlay: Option<String>,
    pub tint: Option<Tint>,
    pub overlay_tint: Option<Tint>,
}

#[derive(Deserialize)]
struct RawBlock {
    #[serde(default)]
    faces: BTreeMap<String, FaceSpec>,
    #[serde(default)]
    render: Render,
    core: Option<String>,
    /// 2x2-block leaf clump drawn near the player on exposed leaves.
    bushy: Option<FaceLook>,
    cover: Option<CoverLook>,
    /// Two-block sheet of a `cross` plant.
    tall: Option<TallLook>,
    /// Tilted petals drawn near the player on `cross` flowers.
    petals: Option<PetalLook>,
    #[serde(default)]
    joins_slope: bool,
    /// Single texture of `cross` blocks (plants, torches).
    texture: Option<String>,
    #[serde(default)]
    model: String,
    light: Option<serde_json::Value>,
    arm: Option<String>,
    parts: Option<serde_json::Value>,
    translucency: Option<f32>,
    emission: Option<f32>,
}

#[derive(Deserialize)]
struct RawBlocks {
    blocks: BTreeMap<String, RawBlock>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockLook {
    pub render: Render,
    faces: BTreeMap<String, FaceLook>,
    core: Option<String>,
    /// Leaf clump texture, see the pack format's `bushy`.
    pub bushy: Option<FaceLook>,
    /// Render-only grass on top of the block, see the pack format's `cover`.
    pub cover: Option<CoverLook>,
    /// Sheet of a plant drawn two blocks high, see the pack format's `tall`.
    pub tall: Option<TallLook>,
    pub petals: Option<PetalLook>,
    /// Sides turn into the top texture where the next block down the slope
    /// also has this set.
    pub joins_slope: bool,
    pub glow: Glow,
    /// Textures used by the block's multi-box model besides its faces.
    pub model_textures: Vec<String>,
}

/// Names of the six faces in [`crate::voxel::vertex::NORMALS`] order.
const FACE_KEYS: [&str; 6] = ["east", "west", "up", "down", "south", "north"];

impl BlockLook {
    /// The look behind a sheet name made by [`crate::voxel::models::Models::add_finishes`],
    /// with its prefix (`bushy:`, `cover:`, `high:` or `tall:`).
    pub fn sheet(&self, prefix: &str) -> Option<&FaceLook> {
        use crate::voxel::finishes::{BUSHY_PREFIX, COVER_PREFIX, HIGH_PREFIX, TALL_PREFIX};
        match prefix {
            BUSHY_PREFIX => self.bushy.as_ref(),
            COVER_PREFIX => self.cover.as_ref().map(|c| &c.look),
            HIGH_PREFIX => self.cover.as_ref()?.high.as_ref(),
            TALL_PREFIX => self.tall.as_ref().map(|t| &t.look),
            _ => None,
        }
    }

    /// Whether the block has any sheet covering 2x2 blocks.
    pub fn has_sheet(&self) -> bool {
        self.bushy.is_some() || self.cover.is_some() || self.tall.is_some()
    }

    /// Look of face `face` (index into `NORMALS`). Specific face wins over
    /// `front` (south, +Z: the face a `Faced` block reserves a slot for) over `side` (horizontal faces) over `all`.
    /// Connector blocks show their core texture on every face, and `cross`
    /// blocks their single texture.
    pub fn face(&self, face: usize) -> Option<FaceLook> {
        let horizontal = !(2..4).contains(&face);
        let keys = [
            Some(FACE_KEYS[face]),
            (face == 4).then_some("front"),
            horizontal.then_some("side"),
            Some("all"),
        ];
        keys.into_iter()
            .flatten()
            .find_map(|k| self.faces.get(k).cloned())
            .or_else(|| {
                self.core.as_ref().map(|t| FaceLook {
                    texture: t.clone(),
                    overlay: None,
                    tint: None,
                    overlay_tint: None,
                })
            })
    }
}

pub fn parse_blocks(json: &str) -> Result<BTreeMap<String, BlockLook>, String> {
    let raw: RawBlocks = serde_json::from_str(json).map_err(|e| format!("blocks.json：{e}"))?;
    Ok(raw
        .blocks
        .into_iter()
        .map(|(name, b)| {
            let plant = b.bushy.is_some() || (b.model == "cross" && b.light.is_none());
            let glow = Glow::new(b.translucency, b.emission, plant, b.light.is_some());
            let model_textures = glow::model_textures(b.arm, b.parts.as_ref());
            let faces = b
                .faces
                .into_iter()
                .map(|(k, v)| {
                    let look = match v {
                        FaceSpec::Name(texture) => FaceLook {
                            texture,
                            overlay: None,
                            tint: None,
                            overlay_tint: None,
                        },
                        FaceSpec::Detail(d) => d,
                    };
                    (k, look)
                })
                .collect();
            (
                name,
                BlockLook {
                    render: b.render,
                    faces,
                    core: b.core.or(b.texture),
                    bushy: b.bushy,
                    cover: b.cover,
                    tall: b.tall,
                    petals: b.petals,
                    joins_slope: b.joins_slope,
                    glow,
                    model_textures,
                },
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flower_reads_its_petals() {
        let json = r#"{"blocks":{"base:rose":{"model":"cross","render":"cutout","texture":"rose",
            "petals":{"texture":"petals_clump","cell":6,"height":10}}}}"#;
        let look = parse_blocks(json).unwrap()["base:rose"]
            .petals
            .clone()
            .unwrap();
        let petals = look.petals(9);
        assert_eq!((petals.texture, petals.cell, petals.height), (9, 6, 10));
        let wild = PetalLook {
            cell: 99,
            height: 200,
            ..look
        };
        let petals = wild.petals(9);
        assert_eq!((petals.cell, petals.height), (15, 15), "越界的值收回范围内");
    }

    const BLOCKS: &str = r##"{"blocks":{
        "base:grass":{"model":"faces","faces":{"down":"dirt",
            "side":{"texture":"dirt","overlay":"edge","overlay_tint":"grass"},
            "up":{"texture":"grass_top","tint":"grass"}}},
        "base:press":{"model":"faces","faces":{"all":"a","side":"b","front":"c","up":"d"}},
        "base:cable":{"model":"connector","core":"cable_core","arm":"cable_arm","radius_px":3},
        "base:torch":{"model":"cross","render":"cutout","texture":"torch","light":{"level":14}},
        "base:glass":{"model":"faces","render":"translucent","faces":{"all":"glass"}}}}"##;

    #[test]
    fn faces_follow_priority_and_tint() {
        let b = parse_blocks(BLOCKS).unwrap();
        let grass = &b["base:grass"];
        assert_eq!(grass.face(2).unwrap().tint, Some(Tint::Grass));
        assert_eq!(grass.face(3).unwrap().texture, "dirt");
        let side = grass.face(0).unwrap();
        assert_eq!(
            (side.overlay.as_deref(), side.overlay_tint),
            (Some("edge"), Some(Tint::Grass))
        );
        let press = &b["base:press"];
        let names: Vec<_> = (0..6).map(|f| press.face(f).unwrap().texture).collect();
        assert_eq!(names, ["b", "b", "d", "a", "c", "b"]);
        // 带朝向的方块只给正面单独的槽位：贴图包的 `front` 必须落在那一面上。
        let registry = mw_world::Registry::new();
        let def = registry
            .texture_slots()
            .solid("test:faced", mw_world::TextureLayout::Faced)
            .unwrap();
        let own = (0..6).filter(|&f| def.textures[f] != def.textures[0]);
        let fronts: Vec<_> = own
            .filter(|&f| press.face(f).unwrap().texture == "c")
            .collect();
        assert_eq!(fronts, [4]);
        assert_eq!(b["base:glass"].render, Render::Translucent);
    }

    #[test]
    fn connectors_use_their_core_and_unknown_faces_are_none() {
        let b = parse_blocks(BLOCKS).unwrap();
        assert!((0..6).all(|f| b["base:cable"].face(f).unwrap().texture == "cable_core"));
        assert!((0..6).all(|f| b["base:torch"].face(f).unwrap().texture == "torch"));
        assert_eq!(b["base:torch"].render, Render::Cutout);
        let empty = parse_blocks(r#"{"blocks":{"x":{"model":"faces"}}}"#).unwrap();
        assert!(empty["x"].face(0).is_none());
    }

    #[test]
    fn manifest_rejects_new_formats_and_odd_sizes() {
        let ok = r#"{"format_version":1,"id":"p","name":"P","tile_size":16,"extra":1}"#;
        assert_eq!(parse_manifest(ok).unwrap().tile_size, 16);
        assert!(
            parse_manifest(&ok.replace("\"format_version\":1", "\"format_version\":2")).is_err()
        );
        assert!(parse_manifest(&ok.replace("16", "24")).is_err());
        assert!(parse_manifest("{").is_err());
    }

    #[test]
    fn default_pack_files_parse() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/packs/default/");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
        assert_eq!(parse_manifest(&read("pack.json")).unwrap().id, "default");
        let blocks = parse_blocks(&read("blocks.json")).unwrap();
        assert!(blocks.len() > 20 && blocks["base:water"].render == Render::Translucent);
        assert!(blocks.values().all(|b| (0..6).all(|f| b.face(f).is_some())));
    }
}
