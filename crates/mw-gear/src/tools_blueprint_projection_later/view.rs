//! 投影显示：层切换、显示设置、卸载记录、材料清单与缺料汇总。

use super::transform::{Placed, Transform};
use std::collections::BTreeMap;

/// 一格相对世界的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellStatus {
    /// 已放对。
    Correct,
    /// 该处是空的。
    Missing,
    /// 该处放了别的方块。
    Wrong,
}

/// 比较蓝图期望的方块与世界里实际的方块。
pub fn status_of(expected: &str, actual: Option<&str>) -> CellStatus {
    match actual {
        None => CellStatus::Missing,
        Some(a) if a == expected => CellStatus::Correct,
        Some(_) => CellStatus::Wrong,
    }
}

/// 显示三档。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerMode {
    /// 全部。
    All,
    /// 当前层。
    CurrentLayer,
    /// 仅错误（缺失与放错）。
    ErrorsOnly,
}

impl LayerMode {
    /// 切到下一档：全部、当前层、仅错误循环。
    pub fn next(self) -> LayerMode {
        match self {
            LayerMode::All => LayerMode::CurrentLayer,
            LayerMode::CurrentLayer => LayerMode::ErrorsOnly,
            LayerMode::ErrorsOnly => LayerMode::All,
        }
    }
}

/// 层切换状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewState {
    /// 当前显示档。
    pub mode: LayerMode,
    /// 当前层号（0 为最底层）。
    pub layer: u32,
    /// 蓝图总层数。
    pub layers: u32,
}

impl ViewState {
    /// 新状态：显示全部，停在最底层。
    pub fn new(layers: u32) -> ViewState {
        ViewState {
            mode: LayerMode::All,
            layer: 0,
            layers,
        }
    }

    /// 按键上下移动当前层，夹在 `0..layers`。
    pub fn move_layer(&mut self, delta: i32) {
        let top = self.layers.saturating_sub(1) as i64;
        self.layer = (self.layer as i64 + delta as i64).clamp(0, top) as u32;
    }

    /// 某格在当前档下是否显示。
    pub fn shows(&self, layer: u32, status: CellStatus) -> bool {
        match self.mode {
            LayerMode::All => true,
            LayerMode::CurrentLayer => layer == self.layer,
            LayerMode::ErrorsOnly => status != CellStatus::Correct,
        }
    }
}

/// 投影标记：世界中的标记物，随存档保存，队伍共享。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectionMarker {
    /// 世界位置。
    pub pos: [i32; 3],
    /// 是否队伍共享（标记物默认共享）。
    pub shared: bool,
    /// 显示档与当前层。
    pub view: ViewState,
}

/// 本地显示设置，只存本地，不改世界。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    /// 是否显示投影。
    pub visible: bool,
    /// 透明度百分比 0..=100（默认 50，暂定）。
    pub opacity: u8,
    /// 是否高亮缺失方块。
    pub highlight_missing: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            visible: true,
            opacity: 50,
            highlight_missing: true,
        }
    }
}

impl Display {
    /// 设置透明度，超过 100 按 100。
    pub fn set_opacity(&mut self, percent: u8) {
        self.opacity = percent.min(100);
    }
}

/// 已加载投影的位置记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedRecord {
    /// 蓝图名称。
    pub name: String,
    /// 加载时的变换（含位置）。
    pub transform: Transform,
}

/// 投影槽：当前加载与卸载后保留的记录。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectionSlot {
    loaded: Option<LoadedRecord>,
    remembered: Option<LoadedRecord>,
}

impl ProjectionSlot {
    /// 加载投影。
    pub fn load(&mut self, name: &str, transform: Transform) {
        let rec = LoadedRecord {
            name: name.to_owned(),
            transform,
        };
        self.remembered = Some(rec.clone());
        self.loaded = Some(rec);
    }

    /// 保留的上次位置记录（存档用）。
    pub fn remembered(&self) -> Option<&LoadedRecord> {
        self.remembered.as_ref()
    }

    /// 由存档里的当前加载与保留记录恢复。
    pub fn from_parts(loaded: Option<LoadedRecord>, remembered: Option<LoadedRecord>) -> Self {
        Self { loaded, remembered }
    }

    /// 卸载当前投影，位置记录保留。
    pub fn unload(&mut self) {
        self.loaded = None;
    }

    /// 当前加载。
    pub fn loaded(&self) -> Option<&LoadedRecord> {
        self.loaded.as_ref()
    }

    /// 回到上次同一处：按保留记录重新加载。
    pub fn reload(&mut self) -> Option<&LoadedRecord> {
        if self.loaded.is_none() {
            self.loaded = self.remembered.clone();
        }
        self.loaded.as_ref()
    }
}

/// 材料清单一行：需要、已放置、背包中有、仓库中有。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialRow {
    /// 方块 id。
    pub block: String,
    /// 需要。
    pub need: u32,
    /// 已放置（世界里放对的）。
    pub placed: u32,
    /// 背包中有。
    pub in_backpack: u32,
    /// 仓库中有。
    pub in_warehouse: u32,
}

/// 生成四列材料清单，按方块 id 排序。
pub fn material_rows<F>(
    projection: &[Placed],
    world: F,
    backpack: &BTreeMap<String, u32>,
    warehouse: &BTreeMap<String, u32>,
) -> Vec<MaterialRow>
where
    F: Fn([i32; 3]) -> Option<String>,
{
    let mut rows: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for p in projection {
        let r = rows.entry(p.block.as_str()).or_default();
        r.0 += 1;
        if status_of(&p.block, world(p.pos).as_deref()) == CellStatus::Correct {
            r.1 += 1;
        }
    }
    rows.into_iter()
        .map(|(b, (need, placed))| MaterialRow {
            block: b.to_owned(),
            need,
            placed,
            in_backpack: backpack.get(b).copied().unwrap_or(0),
            in_warehouse: warehouse.get(b).copied().unwrap_or(0),
        })
        .collect()
}

/// 导出采购清单：还差的数量 = 需要 - 已放置 - 背包 - 仓库，不足才列出。
pub fn purchase_list(rows: &[MaterialRow]) -> Vec<(String, u32)> {
    rows.iter()
        .filter_map(|r| {
            let gap = r
                .need
                .saturating_sub(r.placed + r.in_backpack + r.in_warehouse);
            (gap > 0).then(|| (r.block.clone(), gap))
        })
        .collect()
}

/// 缺料汇总：每种方块在世界里的缺口（缺失与放错的格数）。
pub fn shortfall<F>(projection: &[Placed], world: F) -> BTreeMap<String, u32>
where
    F: Fn([i32; 3]) -> Option<String>,
{
    let mut out = BTreeMap::new();
    for p in projection {
        if status_of(&p.block, world(p.pos).as_deref()) != CellStatus::Correct {
            *out.entry(p.block.clone()).or_insert(0) += 1;
        }
    }
    out
}
