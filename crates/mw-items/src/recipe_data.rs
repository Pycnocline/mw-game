//! 配方数据文件的解析与校验。

use std::collections::HashMap;

use serde::Deserialize;

use crate::item::{DataError, ItemId, ItemRegistry, ItemStack};
use crate::recipe::{Kind, Recipe};

#[derive(Deserialize)]
pub(crate) struct File {
    pub(crate) recipes: Vec<Entry>,
    #[serde(default)]
    pub(crate) insert_before: Vec<crate::catalog::Insertion>,
}

#[derive(Clone, Deserialize)]
struct Amount {
    item: String,
    #[serde(default = "one")]
    count: u32,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Deserialize)]
pub(crate) struct Entry {
    pub(crate) id: String,
    #[serde(default = "hand")]
    station: String,
    output: Amount,
    shape: Option<Vec<String>>,
    key: Option<HashMap<char, String>>,
    shapeless: Option<Vec<String>>,
    inputs: Option<Vec<Amount>>,
    #[serde(default)]
    time_ms: u32,
    #[serde(default)]
    energy: u32,
}

fn hand() -> String {
    "hand".into()
}

/// 解析独立配方表。涉及多表顺序时使用 [`crate::Catalog`]。
pub fn parse(items: &ItemRegistry, text: &str) -> Result<Vec<Recipe>, DataError> {
    let file: File = serde_json::from_str(text)?;
    if !file.insert_before.is_empty() {
        return Err(DataError("分段配方表须通过 Catalog 组装".into()));
    }
    file.recipes.into_iter().map(|e| build(items, e)).collect()
}

fn lookup(items: &ItemRegistry, id: &str, key: &str) -> Result<ItemId, DataError> {
    items
        .id(key)
        .ok_or_else(|| DataError(format!("配方 {id} 引用了未知物品 {key}")))
}

fn stack(items: &ItemRegistry, id: &str, a: &Amount) -> Result<ItemStack, DataError> {
    if a.count == 0 {
        return Err(DataError(format!("配方 {id} 含数量为 0 的条目")));
    }
    Ok(ItemStack::new(lookup(items, id, &a.item)?, a.count))
}

pub(crate) fn build(items: &ItemRegistry, e: Entry) -> Result<Recipe, DataError> {
    let output = stack(items, &e.id, &e.output)?;
    let kind = match (e.shape, e.shapeless, e.inputs) {
        (Some(rows), None, None) => shaped(items, &e.id, &rows, e.key.unwrap_or_default())?,
        (None, Some(list), None) if !list.is_empty() => Kind::Shapeless(
            list.iter()
                .map(|k| lookup(items, &e.id, k))
                .collect::<Result<_, _>>()?,
        ),
        (None, None, Some(list)) if !list.is_empty() => Kind::Process {
            inputs: list
                .iter()
                .map(|a| stack(items, &e.id, a))
                .collect::<Result<_, _>>()?,
            time_ms: e.time_ms,
            energy: e.energy,
        },
        _ => {
            return Err(DataError(format!(
                "配方 {} 须恰好给出 shape、shapeless 或 inputs 之一",
                e.id
            )))
        }
    };
    Ok(Recipe {
        id: e.id,
        station: e.station,
        kind,
        output,
    })
}

fn shaped(
    items: &ItemRegistry,
    id: &str,
    rows: &[String],
    key: HashMap<char, String>,
) -> Result<Kind, DataError> {
    let h = rows.len();
    let w = rows.first().map_or(0, |r| r.chars().count());
    if h == 0 || w == 0 || rows.iter().any(|r| r.chars().count() != w) {
        return Err(DataError(format!("配方 {id} 的形状须为非空矩形")));
    }
    let mut cells = Vec::with_capacity(w * h);
    for c in rows.iter().flat_map(|r| r.chars()) {
        cells.push(if c == ' ' {
            None
        } else {
            let k = key
                .get(&c)
                .ok_or_else(|| DataError(format!("配方 {id} 的符号 {c} 没有定义")))?;
            Some(lookup(items, id, k)?)
        });
    }
    if cells.iter().all(Option::is_none) {
        return Err(DataError(format!("配方 {id} 的形状没有任何配料")));
    }
    Ok(trim(w, cells))
}

/// 去掉四周的空行空列。合成格匹配前也会去掉，两边不一致的配方永远合不出来。
fn trim(w: usize, cells: Vec<Option<ItemId>>) -> Kind {
    let used = |x: usize, y: usize| cells[y * w + x].is_some();
    let h = cells.len() / w;
    let xs: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| used(x, y))).collect();
    let ys: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| used(x, y))).collect();
    let span = |v: &[usize]| v.first().copied().unwrap_or(0)..v.last().map_or(0, |e| e + 1);
    let (xs, ys) = (span(&xs), span(&ys));
    Kind::Shaped {
        w: xs.len(),
        h: ys.len(),
        cells: ys
            .flat_map(|y| xs.clone().map(move |x| y * w + x))
            .map(|i| cells[i])
            .collect(),
    }
}
