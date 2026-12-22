//! 合成内容：按当前内容量的倍数生成假物品、配方、方块、模型和贴图。只写进临时目录。

use mw_items::Catalog;
use mw_play::GameplayPack;
use mw_world::{BlockDef, Registry};
use serde_json::{json, Map, Value};
use std::{fs, path::Path};

/// 每份声明的物品数，模仿内容分成许多小包登记。
const PER_DECL: usize = 200;
/// 合成方块贴图的逻辑编号起点，避开现有编号。
const TEXTURE_AT: u32 = 2_000_000;

/// 当前内容量，合成量按它的倍数减一计算。
#[derive(Clone, Copy)]
pub struct Base {
    pub items: usize,
    pub recipes: usize,
    pub blocks: usize,
}

#[derive(Clone)]
pub struct Synth {
    pub blocks: usize,
    /// 每项是一对（物品声明，配方声明）。
    pub decls: Vec<(String, String)>,
}

fn key(i: usize, blocks: usize) -> String {
    if i < blocks {
        format!("syn_b_{i}")
    } else {
        format!("syn_i_{i}")
    }
}

impl Synth {
    pub fn new(base: Base, mult: usize) -> Self {
        let extra = mult - 1;
        let (items, recipes, blocks) = (
            base.items * extra,
            base.recipes * extra,
            base.blocks * extra,
        );
        let items = items.max(blocks);
        let count = items.div_ceil(PER_DECL);
        let decls = (0..count)
            .map(|d| {
                let range = d * PER_DECL..((d + 1) * PER_DECL).min(items);
                let defs: Vec<Value> = range
                    .clone()
                    .map(|i| json!({"key": key(i, blocks), "name": format!("合成物品{i}"), "category": "material"}))
                    .collect();
                // 配方平均分给各声明，原料只引用已经登记过的合成物品。
                let made: Vec<Value> = (recipes * d / count..recipes * (d + 1) / count)
                    .map(|r| {
                        let out = range.start + r % range.len();
                        let a = key(r % range.end, blocks);
                        let b = key(r * 7 % range.end, blocks);
                        json!({"id": format!("syn_r_{r}"), "output": {"item": key(out, blocks)}, "shapeless": [a, b]})
                    })
                    .collect();
                (json!({"items": defs}).to_string(), json!({"recipes": made}).to_string())
            })
            .collect();
        Self { blocks, decls }
    }

    pub fn append(&self, catalog: &mut Catalog) -> Result<(), mw_items::DataError> {
        for (items, recipes) in &self.decls {
            catalog.append(items, recipes)?;
        }
        Ok(())
    }

    pub fn register(&self, registry: &mut Registry) -> Result<(), String> {
        for i in 0..self.blocks {
            registry.register(BlockDef::solid(
                &format!("base:syn_b_{i}"),
                TEXTURE_AT + i as u32,
            ))?;
        }
        Ok(())
    }
}

impl GameplayPack for Synth {
    fn id(&self) -> &'static str {
        "synth:bench"
    }
    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        self.register(registry)
    }
    fn register_items(&self, catalog: &mut Catalog) -> Result<(), mw_items::DataError> {
        self.append(catalog)
    }
}

fn pngs(dir: &Path) -> Vec<Vec<u8>> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .expect("贴图目录")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    paths.sort();
    paths.iter().filter_map(|p| fs::read(p).ok()).collect()
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("建目录");
    for e in fs::read_dir(from).expect("读目录").flatten() {
        let target = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).expect("复制材质包");
        }
    }
}

fn load(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).expect("读 JSON")).expect("解析 JSON")
}

/// 复制默认材质包，再按倍数添加方块定义、模型和贴图。
pub fn write_pack(from: &Path, to: &Path, base: Base, mult: usize) {
    let _ = fs::remove_dir_all(to);
    copy_tree(from, to);
    let extra = mult - 1;
    let block_png = pngs(&from.join("textures/block"));
    let item_png = pngs(&from.join("textures/item"));
    let mut blocks = load(&from.join("blocks.json"));
    let table: &mut Map<String, Value> = blocks["blocks"].as_object_mut().expect("blocks");
    // 现有带立体部件的方块占比照搬到合成方块上。
    let total = table.len();
    let parts: Vec<Value> = table
        .values()
        .filter_map(|v| v.get("parts").cloned())
        .collect();
    // 方块贴图按现有的复用比例添加：多个方块引用同一张图。
    let images = block_png.len() * extra;
    for i in 0..images {
        fs::write(
            to.join(format!("textures/block/syn_{i}.png")),
            &block_png[i % block_png.len()],
        )
        .expect("写方块贴图");
    }
    for i in 0..base.blocks * extra {
        let t = format!("syn_{}", i % images);
        let mut look =
            json!({"model": "faces", "faces": {"down": t, "front": t, "side": t, "up": t}});
        if !parts.is_empty() && i % total < parts.len() {
            look["parts"] = parts[i % total].clone();
        }
        table.insert(format!("base:syn_b_{i}"), look);
    }
    fs::write(to.join("blocks.json"), blocks.to_string()).expect("写 blocks.json");
    let mut icons = load(&from.join("models/icons.json"));
    let list = icons["icons"].as_array_mut().expect("icons");
    // 图标数按现有图标数的倍数；编号避开和方块同名的物品。
    for i in (base.blocks * extra..).take(item_png.len() * extra) {
        let t = format!("syn_i_{i}");
        list.push(json!({"key": format!("base:{t}"), "texture": format!("item/{t}")}));
        fs::write(
            to.join(format!("textures/item/{t}.png")),
            &item_png[i % item_png.len()],
        )
        .expect("写图标");
    }
    fs::write(to.join("models/icons.json"), icons.to_string()).expect("写 icons.json");
}
