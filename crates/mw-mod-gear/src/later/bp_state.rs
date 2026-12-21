//! 蓝图与投影后期组的状态与只读视图。
//!
//! 世界与库存都在宿主里（见 `crate::host`），本组只记蓝图册、投影位置与显示设置。

use mw_gear::tools_blueprint_projection_later::{
    BlueprintBook, Display, LayerMode, LoadedRecord, ProjectionSlot, ViewState,
};

pub(crate) const MODES: [(LayerMode, &str); 3] = [
    (LayerMode::All, "all"),
    (LayerMode::CurrentLayer, "layer"),
    (LayerMode::ErrorsOnly, "errors"),
];

pub(crate) fn mode_key(m: LayerMode) -> &'static str {
    MODES
        .iter()
        .find(|(x, _)| *x == m)
        .map_or("all", |(_, k)| k)
}

/// 本组的全部运行状态。
pub(crate) struct BpLater {
    pub book: BlueprintBook,
    pub slot: ProjectionSlot,
    pub view: ViewState,
    pub display: Display,
}

impl Default for BpLater {
    fn default() -> Self {
        Self {
            book: BlueprintBook::new(),
            slot: ProjectionSlot::default(),
            view: ViewState::new(1),
            display: Display::default(),
        }
    }
}

/// 一条投影记录的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionView {
    /// 蓝图名称。
    pub name: String,
    /// 顺时针 90 度次数。
    pub quarter_turns: u8,
    /// 是否左右翻转。
    pub mirror: bool,
    /// 投影原点。
    pub offset: [i32; 3],
}

impl From<&LoadedRecord> for ProjectionView {
    fn from(r: &LoadedRecord) -> Self {
        Self {
            name: r.name.clone(),
            quarter_turns: r.transform.quarter_turns,
            mirror: r.transform.mirror,
            offset: r.transform.offset,
        }
    }
}

/// 本组只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintLaterView {
    /// 蓝图册里的名称，按收纳顺序。
    pub names: Vec<String>,
    /// 当前蓝图名称。
    pub current: Option<String>,
    /// 已加载的投影。
    pub loaded: Option<ProjectionView>,
    /// 卸载后保留的位置记录。
    pub remembered: Option<ProjectionView>,
    /// 显示档键名：`all`、`layer`、`errors`。
    pub mode: String,
    /// 当前层号。
    pub layer: u32,
    /// 蓝图总层数。
    pub layers: u32,
    /// 是否显示投影。
    pub visible: bool,
    /// 透明度百分比。
    pub opacity: u8,
    /// 是否高亮缺失方块。
    pub highlight_missing: bool,
}

impl Default for BlueprintLaterView {
    fn default() -> Self {
        view(&BpLater::default())
    }
}

pub(crate) fn view(b: &BpLater) -> BlueprintLaterView {
    BlueprintLaterView {
        names: b.book.names().into_iter().map(String::from).collect(),
        current: b.book.current().map(|c| c.name.clone()),
        loaded: b.slot.loaded().map(Into::into),
        remembered: b.slot.remembered().map(Into::into),
        mode: mode_key(b.view.mode).into(),
        layer: b.view.layer,
        layers: b.view.layers,
        visible: b.display.visible,
        opacity: b.display.opacity,
        highlight_missing: b.display.highlight_missing,
    }
}
