//! 第三人称手里物品的轮廓：向第一人称手的 [`Assets`] 要同一份模型。

use crate::hand::assets::Assets;
use mw_scene::voxel::held::{Grip, Quad};
use std::collections::BTreeMap;

/// 托着的小东西缩小一些，长柄工具按原大伸出手去。
const CARRIED: f32 = 0.62;

#[derive(Default)]
pub struct Outline {
    /// 读不出材质包时只试一次。
    assets: Option<Option<Assets>>,
    made: BTreeMap<String, Vec<Quad>>,
}

impl Outline {
    pub fn of(&mut self, key: &str) -> Vec<Quad> {
        if let Some(quads) = self.made.get(key) {
            return quads.clone();
        }
        let quads = self.load(key).unwrap_or_default();
        self.made.insert(key.to_owned(), quads.clone());
        quads
    }

    fn load(&mut self, key: &str) -> Option<Vec<Quad>> {
        let short = key.strip_prefix("base:")?;
        let assets = self.assets.get_or_insert_with(|| {
            Assets::load()
                .map_err(|e| eprintln!("手持模型不可用：{e}"))
                .ok()
        });
        let thing = assets.as_ref()?.item(short, short)?;
        let image = thing.images.first()?;
        let mut quads = thing.quads;
        if Grip::of(&image.px, image.width, image.height) == Grip::Base {
            for p in quads.iter_mut().flat_map(|q| &mut q.pos) {
                *p = p.map(|v| v * CARRIED);
            }
        }
        Some(quads)
    }
}
