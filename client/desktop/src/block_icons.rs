//! 没有单独图标的方块，用它自己的模型和贴图画出物品栏图标。
//!
//! 图标只交给界面，不进方块贴图数组，所以不占那边的层数。

use mw_graphics::voxel::{
    block_icon::{block_icon, icon_boxes},
    compose::Image,
    pack_load::PackStack,
};
use mw_scene::voxel::parts_spec::{BoxSpec, Templates};
use serde_json::Value;
use std::collections::HashMap;

/// 图标边长，两套自带包都用它。
const SIZE: u32 = 32;
/// 与方块贴图数组相同的取色气候。
const CLIMATE: (f32, f32) = (0.6, 0.5);

/// 材质包里全部方块的外形与贴图。
pub struct BlockIcons {
    stack: PackStack,
    templates: Templates,
    table: Value,
}

impl BlockIcons {
    /// 读设置里选的材质包。
    pub fn load() -> Result<Self, String> {
        let dir = crate::voxel_pack::pack_dir().ok_or("找不到材质包目录")?;
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}：{e}"));
        Ok(Self {
            stack: crate::voxel_pack::load_stack()?,
            templates: Templates::parse(&read("models/templates.json")?)?,
            table: serde_json::from_str(&read("blocks.json")?).map_err(|e| e.to_string())?,
        })
    }

    /// 方块 `name`（带命名空间）的图标；包里没有这个方块时没有图标。
    pub fn draw(&self, name: &str) -> Option<Image> {
        let entry = self.table["blocks"].get(name)?;
        if entry["model"] == "cross" {
            let flat = self.stack.texture(entry["texture"].as_str()?)?;
            return Some(flat.first_frame().resized(SIZE));
        }
        if let Some(parts) = entry.get("parts") {
            let boxes = icon_boxes(&self.templates.expand(parts).ok()?);
            return block_icon(&boxes, &|b, face| self.stack.texture(&b.faces[face]), SIZE);
        }
        self.cube(name)
    }

    /// 整格方块：左边是正面（南），右边是侧面。
    fn cube(&self, name: &str) -> Option<Image> {
        const SOUTH: usize = 4;
        let seen = [(5, SOUTH), (1, 1), (2, 2)];
        let tiles: HashMap<usize, Image> = seen
            .into_iter()
            .filter_map(|(view, face)| {
                Some((view, self.stack.face_image(name, face, SIZE, CLIMATE)?))
            })
            .collect();
        let whole = BoxSpec {
            from: [0; 3],
            to: [32; 3],
            faces: Default::default(),
            tilt: None,
            glow: false,
        };
        block_icon(&[whole], &|_, face| tiles.get(&face), SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_of_the_pack_gets_an_icon() {
        let icons = BlockIcons::load().unwrap();
        let blocks = icons.table["blocks"].as_object().unwrap();
        let bare: Vec<_> = blocks.keys().filter(|k| icons.draw(k).is_none()).collect();
        assert!(blocks.len() > 1000);
        assert!(bare.is_empty(), "画不出图标：{bare:?}");
        assert!(icons.draw("base:no_such_block").is_none());
    }

    #[test]
    fn no_item_falls_back_to_a_colored_square() {
        let (items, _) = mw_play::default_items().unwrap();
        let icons = BlockIcons::load().unwrap();
        let ctx = egui::Context::default();
        let dirs = crate::voxel_pack::stack_dirs();
        let (mut shown, _) = mw_uipaint::PackIcons::load(&ctx, &dirs, &items);
        let before = shown.loaded();
        shown.fill(&ctx, &items, &|name| {
            let icon = icons.draw(&format!("base:{name}"))?;
            Some((icon.width as usize, icon.px))
        });
        assert!(shown.loaded() > before);
        let flat: Vec<_> = items
            .ids()
            .filter(|&id| !shown.has(id))
            .map(|id| &items.get(id).key)
            .collect();
        assert!(flat.is_empty(), "没有图标：{flat:?}");
    }
}
