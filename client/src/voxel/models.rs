//! Multi-box block models for a pack: expands each block's `parts` into a
//! world [`PartsShape`] and interns the texture names the boxes use. The
//! interned ids start high so they never collide with the registry's own
//! block-texture ids; the renderer maps them to resident slots like any other
//! logical id. Reading files and registering the shapes are done by callers.
use crate::voxel::parts_spec::{BoxSpec, PartSpec, Templates};
use crate::voxel::resource::{parse_blocks, Render};
use mw_world::{rotate_arm, Aabb, Arms, BlockFinish, Face, PartBox, PartsShape, Tilt};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// Texture names with this prefix mean "the leaf clump of the named block".
pub const BUSHY_PREFIX: &str = "bushy:";

/// First logical texture id handed out to model textures.
pub const TEXTURE_BASE: u32 = 0x0100_0000;

#[derive(Clone, Debug, Default)]
pub struct Models {
    /// Shape of each block that has `parts`, by block name.
    pub shapes: Vec<(String, Arc<PartsShape>)>,
    features: HashMap<String, String>,
    /// 十字面片方块与其点选范围，见 [`Models::add_crosses`]。
    pub crosses: Vec<(String, Aabb)>,
    names: Vec<String>,
    index: HashMap<String, u32>,
    icons: HashMap<String, u32>,
    /// Extra drawing of plain blocks (slopes, leaf clumps), by block name.
    pub finishes: Vec<(String, BlockFinish)>,
    /// Blocks whose tiles have holes or tinted glass, so neighbors stay visible.
    pub see_through: Vec<(String, Render)>,
}

impl Models {
    fn intern(&mut self, name: &str) -> u32 {
        if let Some(&id) = self.index.get(name) {
            return id;
        }
        let id = TEXTURE_BASE + self.names.len() as u32;
        self.names.push(name.to_string());
        self.index.insert(name.to_string(), id);
        id
    }

    fn part_box(&mut self, b: &BoxSpec) -> PartBox {
        PartBox {
            aabb: Aabb::new(b.from, b.to),
            textures: std::array::from_fn(|i| self.intern(&b.faces[i])),
            tilt: b.tilt.map_or(Tilt::NONE, |t| Tilt {
                dir: t.dir,
                deg: t.deg,
                pivot: t.pivot,
                shift: t.shift,
            }),
        }
    }

    fn shape(&mut self, spec: &PartSpec, group: u8) -> Result<PartsShape, String> {
        let body: Vec<PartBox> = if spec.boxes.is_empty() {
            &spec.core
        } else {
            &spec.boxes
        }
        .iter()
        .map(|b| self.part_box(b))
        .collect();
        if spec.arm.is_empty() {
            return Ok(PartsShape::new(body, None)?.rotated_y(spec.turns));
        }
        let authored: Vec<PartBox> = spec.arm.iter().map(|b| self.part_box(b)).collect();
        let arms = Arms {
            group,
            boxes: std::array::from_fn(|i| {
                let level = !matches!(Face::ALL[i], Face::PosY | Face::NegY);
                if level || !spec.fence {
                    rotate_arm(&authored, Face::ALL[i])
                } else {
                    Vec::new()
                }
            }),
        };
        let shape = PartsShape::new(body, Some(arms))?;
        Ok(if spec.fence {
            shape.with_solid_arms()
        } else {
            shape
        })
    }

    /// Builds the shapes of every block in a pack's `blocks.json` text that has
    /// `parts`. `group` gives the connection group of a conduit block by name.
    /// Equal expansions share one shape. A block that cannot be built is an
    /// error naming the block.
    pub fn from_pack(
        templates: &Templates,
        blocks_json: &str,
        group: &dyn Fn(&str) -> u8,
    ) -> Result<Models, String> {
        let root: Value =
            serde_json::from_str(blocks_json).map_err(|e| format!("blocks.json：{e}"))?;
        let table = root
            .get("blocks")
            .and_then(Value::as_object)
            .ok_or("blocks.json 缺少 blocks")?;
        let mut names: Vec<&String> = table.keys().collect();
        names.sort();
        let mut out = Models::default();
        let mut cache: HashMap<(PartSpec, u8), Arc<PartsShape>> = HashMap::new();
        for name in names {
            let Some(parts) = table[name].get("parts") else {
                continue;
            };
            if let Some(feature) = table[name].get("feature").and_then(Value::as_str) {
                out.features.insert(name.clone(), feature.to_owned());
            }
            let at = |e: String| format!("{name}：{e}");
            let spec = templates.expand(parts).map_err(at)?;
            let key = (spec.clone(), group(name));
            let shape = match cache.get(&key) {
                Some(s) => s.clone(),
                None => {
                    let s = Arc::new(
                        out.shape(&spec, key.1)
                            .map_err(|e| format!("{name}：{e}"))?,
                    );
                    cache.insert(key, s.clone());
                    s
                }
            };
            out.shapes.push((name.clone(), shape));
        }
        Ok(out)
    }

    /// 方块模型所属的可选玩法特性。共用同一几何的方块仍可有不同归属。
    pub fn feature(&self, name: &str) -> Option<&str> {
        self.features.get(name).map(String::as_str)
    }

    /// Registers the item icons of `models/icons.json`: each icon texture gets
    /// a logical id like a model texture does. Icons whose entry is malformed
    /// are an error; icons whose PNG is missing show the missing tile later.
    pub fn add_icons(&mut self, icons_json: &str) -> Result<(), String> {
        let root: Value =
            serde_json::from_str(icons_json).map_err(|e| format!("icons.json：{e}"))?;
        let list = root
            .get("icons")
            .and_then(Value::as_array)
            .ok_or("icons.json 缺少 icons")?;
        for icon in list {
            let field = |k: &str| icon.get(k).and_then(Value::as_str);
            let (Some(key), Some(texture)) = (field("key"), field("texture")) else {
                return Err("icons.json：图标缺少 key 或 texture".into());
            };
            let id = self.intern(texture);
            self.icons.insert(key.to_string(), id);
        }
        Ok(())
    }

    /// Reads the extra drawing of plain blocks. A leaf clump's texture name points
    /// back at its block, so the tile builder can apply the block's own tint.
    pub fn add_finishes(&mut self, blocks_json: &str) -> Result<(), String> {
        for (name, look) in parse_blocks(blocks_json)? {
            if look.render != Render::Opaque {
                self.see_through.push((name.clone(), look.render));
            }
            let bushy = look
                .bushy
                .map(|_| self.intern(&format!("{BUSHY_PREFIX}{name}")));
            let petals = look.petals.map(|p| p.petals(self.intern(&p.texture)));
            let finish = BlockFinish {
                joins_slope: look.joins_slope,
                bushy,
                petals,
            };
            if finish != BlockFinish::default() {
                self.finishes.push((name, finish));
            }
        }
        Ok(())
    }

    /// Logical texture id of an item's icon, by item key such as `base:stone`.
    pub fn icon_id(&self, key: &str) -> Option<u32> {
        self.icons.get(key).copied()
    }

    /// Every item icon as (item key, logical texture id).
    pub fn icons(&self) -> impl Iterator<Item = (&str, u32)> {
        self.icons.iter().map(|(k, id)| (k.as_str(), *id))
    }

    /// Every interned texture as (logical id, pack texture name).
    pub fn textures(&self) -> impl Iterator<Item = (u32, &str)> {
        self.names
            .iter()
            .enumerate()
            .map(|(i, n)| (TEXTURE_BASE + i as u32, n.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_get_their_own_logical_ids() {
        let mut m = Models::default();
        m.add_icons(
            r#"{"format":1,"cell":16,"icons":[{"key":"base:a","texture":"item/a"},{"key":"base:b","texture":"item/b"}]}"#,
        )
        .unwrap();
        let (a, b) = (m.icon_id("base:a").unwrap(), m.icon_id("base:b").unwrap());
        assert_ne!(a, b);
        assert!(a >= TEXTURE_BASE);
        assert_eq!(m.icon_id("base:none"), None);
        assert!(m.textures().any(|(id, n)| id == a && n == "item/a"));
        assert!(m.add_icons(r#"{"icons":[{"key":"x"}]}"#).is_err());
    }

    use serde_json::json;

    fn templates() -> Templates {
        Templates::parse(
            &json!({"templates": {"wire": {"params": ["tex"],
                "core": [{"from": [6, 6, 6], "to": [10, 10, 10], "faces": {"all": {"param": "tex"}}}],
                "arm": [{"from": [10, 7, 7], "to": [16, 9, 9], "faces": {"all": "rail"}}]},
                "box": {"params": [], "boxes": [{"from": [0, 0, 0], "to": [8, 8, 8], "faces": {"all": "body", "north": "front"}}]}}})
            .to_string(),
        )
        .unwrap()
    }

    fn pack(extra: Value) -> String {
        let mut blocks = json!({
            "base:cable": {"parts": {"template": "wire", "params": {"tex": "c"}}},
            "base:cable_t1": {"parts": {"template": "wire", "params": {"tex": "c"}}},
            "base:press": {"parts": {"template": "box", "params": {}}},
            "base:stone": {"faces": {"all": "stone"}}
        });
        if let (Some(b), Some(e)) = (blocks.as_object_mut(), extra.as_object()) {
            b.extend(e.clone());
        }
        json!({ "blocks": blocks }).to_string()
    }

    fn build(extra: Value) -> Result<Models, String> {
        Models::from_pack(&templates(), &pack(extra), &|n| {
            u8::from(n.contains("pipe"))
        })
    }

    #[test]
    fn blocks_with_parts_get_shapes_and_others_are_skipped() {
        let m = build(json!({})).unwrap();
        let names: Vec<&str> = m.shapes.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["base:cable", "base:cable_t1", "base:press"]);
    }

    #[test]
    fn equal_expansions_share_one_shape_and_textures_are_interned_once() {
        let m = build(json!({})).unwrap();
        assert!(Arc::ptr_eq(&m.shapes[0].1, &m.shapes[1].1));
        let ids: Vec<(u32, &str)> = m.textures().collect();
        assert_eq!(ids.iter().filter(|t| t.1 == "c").count(), 1);
        assert!(ids.iter().all(|t| t.0 >= TEXTURE_BASE));
    }

    #[test]
    fn conduit_gets_arms_in_six_directions_and_machine_does_not() {
        let m = build(json!({})).unwrap();
        let arms = m.shapes[0].1.arms().unwrap();
        assert!(arms.boxes.iter().all(|b| b.len() == 1));
        assert!(m.shapes[2].1.arms().is_none());
    }

    #[test]
    fn a_bad_block_is_an_error_naming_it() {
        let err =
            build(json!({"base:bad": {"parts": {"template": "wire", "params": {}}}})).unwrap_err();
        assert!(err.contains("base:bad"), "{err}");
    }

    #[test]
    fn the_default_pack_builds_within_the_box_limits() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/packs/default/");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
        let templates = Templates::parse(&read("models/templates.json")).unwrap();
        let m = Models::from_pack(&templates, &read("blocks.json"), &|_| 0).unwrap();
        assert!(m.shapes.len() >= 30, "{}", m.shapes.len());
        let cable = m.shapes.iter().find(|s| s.0 == "base:cable_t3").unwrap();
        assert!(cable.1.arms().is_some());
        let press = m.shapes.iter().find(|s| s.0 == "base:press").unwrap();
        assert!(press.1.arms().is_none() && press.1.boxes().len() > 5);
        // Far fewer distinct shapes than blocks would mean tiers share geometry.
        assert!(m.textures().count() > 10);
    }
}
