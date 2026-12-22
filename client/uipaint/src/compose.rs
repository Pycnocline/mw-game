//! 材质包 `compose.json` / `materials.json` / `templates/` 的按需组合与缓存。
//! 色带公式与 `tools/pack_compose.py` 逐字节一致。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::image::{alpha_composite, apply_template, read_png_rgba, IconPixels, RawImage};
use crate::json::{self, Json};

/// 五阶色带混合目标（从暗到亮），与 `docs/design/art/resource-pack-format.md` 一致。
const TARGETS: [Option<([u8; 3], u32)>; 5] = [
    Some(([0x10, 0x14, 0x1E], 72)),
    Some(([0x1C, 0x25, 0x40], 45)),
    None,
    Some(([0xFF, 0xE6, 0xB4], 30)),
    Some(([0xFF, 0xFA, 0xF0], 62)),
];

/// 按整数公式混合通道：`(a*(100-w) + b*w + 50) / 100`。
fn mix(a: u8, b: u8, w: u32) -> u8 {
    ((a as u32 * (100 - w) + b as u32 * w + 50) / 100) as u8
}

/// 解析 `#rrggbb`。
fn hex_rgb(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

/// 由基色推导 5 阶 RGBA 色带。
fn derive_ramp(base: [u8; 3]) -> [[u8; 4]; 5] {
    TARGETS.map(|target| match target {
        None => [base[0], base[1], base[2], 255],
        Some((rgb, w)) => [
            mix(base[0], rgb[0], w),
            mix(base[1], rgb[1], w),
            mix(base[2], rgb[2], w),
            255,
        ],
    })
}

fn parse_ramp(spec: &Json) -> Option<[[u8; 4]; 5]> {
    if let Some(arr) = spec.get("ramp").and_then(Json::as_array) {
        if arr.len() != 5 {
            return None;
        }
        let mut ramp = [[0; 4]; 5];
        for (slot, item) in ramp.iter_mut().zip(arr) {
            let rgb = hex_rgb(item.as_str()?)?;
            *slot = [rgb[0], rgb[1], rgb[2], 255];
        }
        return Some(ramp);
    }
    let rgb = hex_rgb(spec.get("color")?.as_str()?)?;
    Some(derive_ramp(rgb))
}

enum RampSource {
    Material,
    Named(String),
}

enum Layer {
    Texture(String),
    Template { template: String, ramp: RampSource },
}

struct Family {
    prefix: String,
    suffix: String,
    allowed: HashSet<String>,
    layers: Vec<Layer>,
}

/// 单个材质包的组合配方与缓存。
pub(crate) struct PackCompose {
    dir: PathBuf,
    materials: HashMap<String, [[u8; 4]; 5]>,
    families: Vec<Family>,
    images: RefCell<HashMap<PathBuf, Option<RawImage>>>,
    cache: RefCell<HashMap<String, Option<IconPixels>>>,
}

impl PackCompose {
    /// 读取 `dir` 下的 `compose.json` 与 `materials.json`。文件不存在时返回 `Ok(None)`。
    pub(crate) fn load(dir: &Path) -> Result<Option<Self>, String> {
        let (compose_path, materials_path) = (dir.join("compose.json"), dir.join("materials.json"));
        if !compose_path.is_file() || !materials_path.is_file() {
            return Ok(None);
        }
        let compose_text =
            fs::read_to_string(&compose_path).map_err(|e| format!("compose.json：{e}"))?;
        let materials_text =
            fs::read_to_string(&materials_path).map_err(|e| format!("materials.json：{e}"))?;
        let compose_json = json::parse(&compose_text).map_err(|e| format!("compose.json：{e}"))?;
        let materials_json =
            json::parse(&materials_text).map_err(|e| format!("materials.json：{e}"))?;

        let mat_obj = materials_json
            .get("materials")
            .and_then(Json::as_object)
            .ok_or("materials.json 缺少 materials")?;
        let materials: HashMap<String, [[u8; 4]; 5]> = mat_obj
            .iter()
            .filter_map(|(name, spec)| Some((name.clone(), parse_ramp(spec)?)))
            .collect();
        let groups = materials_json
            .get("groups")
            .and_then(Json::as_object)
            .ok_or("materials.json 缺少 groups")?;
        let fam_obj = compose_json
            .get("families")
            .and_then(Json::as_object)
            .ok_or("compose.json 缺少 families")?;

        let mut fam_names: Vec<&String> = fam_obj.keys().collect();
        fam_names.sort();
        let families = fam_names
            .into_iter()
            .filter_map(|name| parse_family(&fam_obj[name], groups))
            .collect();
        Ok(Some(Self {
            dir: dir.to_path_buf(),
            materials,
            families,
            images: RefCell::default(),
            cache: RefCell::default(),
        }))
    }

    /// 反查 `key` 对应的族与材料，按配方合成并缓存结果。
    pub(crate) fn compose(&self, key: &str, problems: &RefCell<Vec<String>>) -> Option<IconPixels> {
        if let Some(cached) = self.cache.borrow().get(key) {
            return cached.clone();
        }
        let result = self.build(key, problems);
        self.cache
            .borrow_mut()
            .insert(key.to_owned(), result.clone());
        result
    }

    fn build(&self, key: &str, problems: &RefCell<Vec<String>>) -> Option<IconPixels> {
        let (family, mat_name, mat_ramp) = self.families.iter().find_map(|f| {
            let mat = key.strip_prefix(&f.prefix)?.strip_suffix(&f.suffix)?;
            if mat.is_empty() || !f.allowed.contains(mat) {
                return None;
            }
            Some((f, mat, self.materials.get(mat)?))
        })?;
        let mut canvas: Option<RawImage> = None;
        for layer in &family.layers {
            let part = match layer {
                Layer::Texture(tex) => {
                    let path = self.dir.join("textures").join(format!("{tex}.png"));
                    self.read_cached(&path, problems)?
                }
                Layer::Template { template, ramp } => {
                    let path = self.dir.join("templates").join(format!("{template}.png"));
                    let tpl = self.read_cached(&path, problems)?;
                    let chosen = match ramp {
                        RampSource::Material => mat_ramp,
                        RampSource::Named(name) => self.materials.get(name).or_else(|| {
                            problems
                                .borrow_mut()
                                .push(format!("compose({mat_name})：找不到材料色带 {name}"));
                            None
                        })?,
                    };
                    apply_template(&tpl, chosen)
                }
            };
            canvas = Some(match canvas {
                None => part,
                Some(base) => alpha_composite(base, &part),
            });
        }
        let out = canvas?;
        (out.width > 0 && out.width == out.height).then_some((out.width, out.px))
    }

    fn read_cached(&self, path: &Path, problems: &RefCell<Vec<String>>) -> Option<RawImage> {
        if let Some(hit) = self.images.borrow().get(path) {
            return hit.clone();
        }
        let decoded = read_png_rgba(path)
            .map_err(|e| {
                problems
                    .borrow_mut()
                    .push(format!("{}：{e}", path.display()))
            })
            .ok();
        self.images
            .borrow_mut()
            .insert(path.to_path_buf(), decoded.clone());
        decoded
    }
}

fn parse_family(fam: &Json, groups: &HashMap<String, Json>) -> Option<Family> {
    if fam.get("kind").and_then(Json::as_str) != Some("item") {
        return None;
    }
    let (prefix, suffix) = fam
        .get("name")
        .and_then(Json::as_str)?
        .split_once("{material}")?;
    let group = fam.get("group").and_then(Json::as_str)?;
    let allowed: HashSet<String> = groups
        .get(group)
        .and_then(Json::as_array)?
        .iter()
        .filter_map(Json::as_str)
        .map(str::to_owned)
        .collect();
    let raw_layers = fam.get("layers").and_then(Json::as_array)?;
    if raw_layers.is_empty() {
        return None;
    }
    let layers = raw_layers
        .iter()
        .map(|raw| {
            if let Some(tex) = raw.get("texture").and_then(Json::as_str) {
                Some(Layer::Texture(tex.to_owned()))
            } else {
                let template = raw.get("template").and_then(Json::as_str)?.to_owned();
                let ramp = match raw.get("ramp").and_then(Json::as_str) {
                    None | Some("material") => RampSource::Material,
                    Some(other) => RampSource::Named(other.to_owned()),
                };
                Some(Layer::Template { template, ramp })
            }
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Family {
        prefix: prefix.to_owned(),
        suffix: suffix.to_owned(),
        allowed,
        layers,
    })
}
