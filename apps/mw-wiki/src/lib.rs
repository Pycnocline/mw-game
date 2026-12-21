//! 物品与配方百科的数据导出。只通过 `mw-content` 与 `mw-items` 的公开接口取数，
//! 生成可被静态页面直接加载的 `data.js`。页面本身在 `web/wiki/`，不依赖服务端。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use mw_items::{Catalog, Category, ItemId, ItemRegistry, Kind, Recipe, RecipeRegistry};
use mw_runtime::PackPlan;
use serde_json::{json, Value};

/// 导出文件的格式版本，页面据此拒绝读不懂的数据。
pub const FORMAT: u32 = 1;

fn category(c: Category) -> &'static str {
    match c {
        Category::Tool => "tool",
        Category::Device => "device",
        Category::Block => "block",
        Category::Material => "material",
        Category::Other => "other",
    }
}

fn stack(items: &ItemRegistry, id: ItemId, n: u32) -> Value {
    json!({ "item": items.get(id).key, "n": n })
}

fn recipe(items: &ItemRegistry, r: &Recipe) -> Value {
    let mut out = json!({
        "id": r.id,
        "station": r.station,
        "output": stack(items, r.output.item, r.output.count),
    });
    match &r.kind {
        Kind::Shaped { w, h, cells } => {
            out["type"] = "shaped".into();
            out["w"] = (*w).into();
            out["h"] = (*h).into();
            out["cells"] = cells
                .iter()
                .map(|c| c.map_or(Value::Null, |i| items.get(i).key.clone().into()))
                .collect();
        }
        Kind::Shapeless(_) => {
            out["type"] = "shapeless".into();
            out["inputs"] = r
                .ingredients()
                .iter()
                .map(|s| stack(items, s.item, s.count))
                .collect();
        }
        Kind::Process {
            inputs,
            time_ms,
            energy,
        } => {
            out["type"] = "process".into();
            out["inputs"] = inputs
                .iter()
                .map(|s| stack(items, s.item, s.count))
                .collect();
            out["time_ms"] = (*time_ms).into();
            out["energy"] = (*energy).into();
        }
    }
    out
}

/// 把物品表与配方表整理成百科数据：物品列表、配方列表和制作地点中文名。
pub fn export(items: &ItemRegistry, recipes: &RecipeRegistry) -> Value {
    let item_list: Vec<Value> = items
        .ids()
        .map(|id| {
            let d = items.get(id);
            json!({ "key": d.key, "name": d.name, "category": category(d.category), "stack": d.max_stack, "color": d.color })
        })
        .collect();
    let recipe_list: Vec<Value> = recipes.all().iter().map(|r| recipe(items, r)).collect();
    // 制作地点若恰好是某个物品的标识，附上其名称，页面把它显示成机器名。
    let mut stations = serde_json::Map::new();
    for r in recipes.all() {
        if let Some(id) = items.id(&r.station) {
            stations.insert(r.station.clone(), items.get(id).name.clone().into());
        }
    }
    json!({ "format": FORMAT, "items": item_list, "recipes": recipe_list, "stations": stations })
}

/// 百科收录的玩法包标识，与服务端装配的物品来源一致。
const PACKS: [&str; 13] = [
    "machine",
    "logistics",
    "structure",
    "power",
    "fluidfield",
    "vault",
    "farm",
    "husbandry",
    "combat",
    "endgame",
    "magic",
    "blocks",
    "culture",
];

/// 全部内置玩法包的完整百科数据。装配顺序与服务端、单机一致：基础沙盒、各包物品，
/// 再接各包的后置物品（工业分片等）。只用 `mw-packs` 与 `mw-sandbox` 的公开接口。
pub fn default_export() -> Result<Value, String> {
    let packs = mw_packs::builtin();
    let plan = PackPlan {
        ordered: packs
            .manifests()
            .into_iter()
            .filter(|m| PACKS.contains(&m.id))
            .collect(),
    };
    let fill = |catalog: &mut Catalog| -> Result<(), String> {
        mw_sandbox::append_items(catalog).map_err(|e| format!("{e:?}"))?;
        packs
            .append_items(&plan, catalog)
            .map_err(|e| format!("{e:?}"))?;
        Ok(())
    };
    let mut catalog = Catalog::default();
    fill(&mut catalog)?;
    let mut probe = Catalog::default();
    fill(&mut probe)?;
    let known = probe.build().map_err(|e| format!("{e:?}"))?.0;
    packs
        .append_late_items(&plan, &mut catalog, &known)
        .map_err(|e| format!("{e:?}"))?;
    let (items, recipes) = catalog.build().map_err(|e| format!("{e:?}"))?;
    Ok(export(&items, &recipes))
}

/// 序列化成 `window.MW_WIKI = {...};`，让页面用 file:// 直接打开。
pub fn to_script(data: &Value) -> String {
    format!("window.MW_WIKI = {};\n", data)
}

/// 页面文件，随程序编进去，输出目录不依赖源码树。
const PAGE: [(&str, &str); 3] = [
    ("index.html", include_str!("../../../web/wiki/index.html")),
    ("wiki.css", include_str!("../../../web/wiki/wiki.css")),
    ("wiki.js", include_str!("../../../web/wiki/wiki.js")),
];

/// 在 `dir` 写出整个静态站：`data.js` 与页面文件。
pub fn write_site(dir: &std::path::Path, data: &Value) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("data.js"), to_script(data))?;
    for (name, text) in PAGE {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}
