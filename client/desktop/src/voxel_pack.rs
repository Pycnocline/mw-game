//! 体素局用的材质包：找目录、读三维模型、生成纹理数组。

use mw_graphics::voxel::{compose, pack_load, textures::TileSet};
use mw_scene::voxel::{cross::cross_bounds, models::Models, parts_spec::Templates};
use std::{env, fs, path::PathBuf};

/// 材质包目录：`MW_PACK` 优先，否则从当前目录和程序所在目录向上找 `assets/packs/default`。
pub fn pack_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("MW_PACK") {
        return Some(PathBuf::from(dir));
    }
    [env::current_dir().ok(), env::current_exe().ok()]
        .into_iter()
        .flatten()
        .flat_map(|start| start.ancestors().map(PathBuf::from).collect::<Vec<_>>())
        .map(|dir| dir.join("assets/packs/default"))
        .find(|dir| dir.join("pack.json").is_file())
}

/// 材质包 `pack.json` 里 `ui_theme` 是否为 `modern`；缺省是经典界面。
pub fn modern_ui() -> bool {
    pack_dir()
        .and_then(|dir| fs::read_to_string(dir.join("pack.json")).ok())
        .is_some_and(|text| declares_modern(&text))
}

fn declares_modern(manifest: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(manifest).is_ok_and(|v| v["ui_theme"] == "modern")
}

/// 读资源包的三维模型。读不出来时用空表，方块照旧画成整格，问题写进日志。
pub fn models() -> (Models, Vec<String>) {
    let built = pack_dir()
        .ok_or_else(|| "找不到材质包目录".to_string())
        .and_then(|dir| {
            let read = |f: &str| fs::read_to_string(dir.join(f)).map_err(|e| format!("{f}：{e}"));
            let templates = Templates::parse(&read("models/templates.json")?)?;
            let blocks = read("blocks.json")?;
            let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group)?;
            models.add_finishes(&blocks)?;
            let pack = pack_load::load_dir(&dir)?;
            add_crosses(&mut models, &blocks, pack)?;
            // Item icons are optional: without the manifest drops show the missing tile.
            if let Ok(icons) = read("models/icons.json") {
                models.add_icons(&icons)?;
            }
            Ok(models)
        });
    match built {
        Ok(models) => (models, Vec::new()),
        Err(e) => (Models::default(), vec![format!("三维模型不可用：{e}")]),
    }
}

/// 花草按贴图的不透明范围定点选盒。
fn add_crosses(models: &mut Models, blocks: &str, pack: pack_load::Pack) -> Result<(), String> {
    let stack = pack_load::PackStack::new(vec![pack]);
    models.add_crosses(blocks, &|name| {
        let image = stack.texture(name)?.first_frame();
        cross_bounds(&image.px, image.width)
    })
}

/// 给方块表里每个贴图槽一层材质，模型贴图按名称各占一层。找不到材质包时用纯色占位，游戏照常可玩。
pub fn tiles(blocks: &[(String, [u16; 6])], named: &[(u16, String)]) -> (TileSet, Vec<String>) {
    let loaded = pack_dir()
        .ok_or_else(|| "找不到材质包目录".to_string())
        .and_then(|dir| pack_load::load_dir(&dir));
    match loaded {
        Ok(pack) => {
            let (mut set, log) =
                pack_load::PackStack::new(vec![pack]).build_tiles_named(blocks, named, (0.6, 0.5));
            // 槽位 0 留给缺失贴图。编号超出一页的面也落在这里，不能被它们的贴图占掉。
            if let Some(first) = set.layers.first_mut() {
                *first = compose::missing(set.size).px;
            }
            (set, log)
        }
        Err(e) => {
            let count = blocks
                .iter()
                .flat_map(|b| b.1)
                .chain(named.iter().map(|n| n.0))
                .max()
                .map_or(1, |m| m as usize + 1);
            (
                TileSet::placeholder(count),
                vec![format!("材质包不可用，用占位色：{e}")],
            )
        }
    }
}

#[cfg(test)]
mod tests;
