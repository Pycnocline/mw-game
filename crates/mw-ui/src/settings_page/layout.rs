//! 设置页布局几何与标签页定义。

use crate::draw::Rect;
use crate::scale::SETTINGS_WIDTH;
use crate::settings::{Field, FIELDS};
use crate::theme::PAD;

/// 页签：名称和这一页的控件。
pub const TABS: [(&str, &[Cell]); 6] = [
    (
        "settings.tab.graphics",
        &[
            Cell::Field(Field::RenderDistance),
            Cell::Field(Field::DetailDistance),
            Cell::Field(Field::SimulationDistance),
            Cell::Field(Field::Fov),
            Cell::Field(Field::Shaders),
            Cell::Field(Field::BlockPack),
            Cell::Field(Field::BushyLeaves),
            Cell::Field(Field::GroundCover),
            Cell::Field(Field::Particles),
            Cell::Field(Field::Glow),
            Cell::Field(Field::GlobalLight),
            Cell::Field(Field::DepthBlur),
            Cell::Field(Field::RenderScale),
            Cell::Field(Field::Upscale),
            Cell::Field(Field::UpscaleMethod),
            Cell::Field(Field::Sharpness),
            Cell::Field(Field::FrameGen),
            Cell::Field(Field::Vsync),
            Cell::Field(Field::FpsCap),
            Cell::Field(Field::ShowFps),
            Cell::PerfTest,
        ],
    ),
    (
        "settings.tab.controls",
        &[Cell::Field(Field::Sensitivity), Cell::Keys, Cell::PadBinds],
    ),
    (
        "settings.tab.accessibility",
        &[
            Cell::Field(Field::SneakMode),
            Cell::Field(Field::SprintMode),
            Cell::Field(Field::InvertMouseY),
            Cell::Field(Field::InvertPadY),
            Cell::Field(Field::VehicleTilt),
            Cell::Field(Field::BlastShake),
            Cell::Field(Field::ToggleAttack),
            Cell::Field(Field::ToggleUse),
            Cell::Field(Field::StickDeadzone),
            Cell::Field(Field::TriggerThreshold),
        ],
    ),
    (
        "settings.tab.audio",
        &[
            Cell::Field(Field::Volume),
            Cell::Field(Field::MuteUnfocused),
            Cell::Field(Field::AudioMusic),
            Cell::Field(Field::AudioAmbient),
            Cell::Field(Field::AudioBlocks),
            Cell::Field(Field::AudioMovement),
            Cell::Field(Field::AudioCreatures),
            Cell::Field(Field::AudioUi),
        ],
    ),
    (
        "settings.tab.interface",
        &[
            Cell::Field(Field::GuiScale),
            Cell::Field(Field::LookPanel),
            Cell::Field(Field::AdvancedTips),
            Cell::Field(Field::Language),
            Cell::Field(Field::UiStyle),
            Cell::Field(Field::UiBrightness),
        ],
    ),
    (
        "settings.tab.dev",
        &[
            Cell::Field(Field::DevProbe),
            Cell::Field(Field::ThreadAuto),
            Cell::Field(Field::SimThreads),
            Cell::Field(Field::ChunkThreads),
        ],
    ),
];

/// 一页里的一个控件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 滑条或开关。
    Field(Field),
    /// 打开按键设置。
    Keys,
    /// 打开手柄按键设置。
    PadBinds,
    /// 打开性能测试页。
    PerfTest,
}

pub(super) const CELL_H: f32 = 34.0;
pub(super) const GAP: f32 = 12.0;
const HEAD_H: f32 = 30.0;
const TABS_H: f32 = 26.0;
const FOOT_H: f32 = 34.0;
const NOTICE_H: f32 = 20.0;
pub(super) const BAR_W: f32 = 6.0;
/// 单列和双列的分界：每列至少这么宽才排两列。
pub(super) const MIN_COL: f32 = 200.0;

/// 当前窗口大小下的几何。
pub(super) struct Geometry {
    pub(super) panel: Rect,
    pub(super) tabs: Vec<Rect>,
    pub(super) viewport: Rect,
    pub(super) cols: usize,
    pub(super) cell_w: f32,
    pub(super) visible_rows: usize,
    pub(super) notice_rect: Option<Rect>,
    pub(super) done: Rect,
}

pub(super) fn is_audio_tab(tab: usize) -> bool {
    TABS.get(tab)
        .is_some_and(|(key, _)| *key == "settings.tab.audio")
}

pub(super) fn geometry(size: (f32, f32), rows_needed: usize, has_notice: bool) -> Geometry {
    let width = SETTINGS_WIDTH.min((size.0 - 8.0).max(120.0));
    let inner = width - 2.0 * PAD - BAR_W - 4.0;
    let cols = if inner >= 2.0 * MIN_COL + GAP { 2 } else { 1 };
    let cell_w = (inner - GAP * (cols as f32 - 1.0)) / cols as f32;
    let notice_h = if has_notice { NOTICE_H } else { 0.0 };
    let fixed = HEAD_H + TABS_H + 6.0 + notice_h + FOOT_H + PAD;
    let fit = (((size.1 - 8.0 - fixed) / CELL_H).floor() as usize).max(1);
    let visible_rows = fit.min(rows_needed.max(1));
    let h = fixed + visible_rows as f32 * CELL_H;
    let panel = Rect::new(
        ((size.0 - width) / 2.0).floor(),
        ((size.1 - h) / 2.0).floor().max(0.0),
        width,
        h,
    );
    let tab_w = (width - 2.0 * PAD) / TABS.len() as f32;
    let tabs = (0..TABS.len())
        .map(|i| {
            Rect::new(
                panel.x + PAD + i as f32 * tab_w,
                panel.y + HEAD_H,
                tab_w - 4.0,
                TABS_H,
            )
        })
        .collect();
    let viewport = Rect::new(
        panel.x + PAD,
        panel.y + HEAD_H + TABS_H + 6.0,
        inner,
        visible_rows as f32 * CELL_H,
    );
    let notice_rect = has_notice.then(|| {
        Rect::new(
            panel.x + PAD,
            viewport.bottom() + 1.0,
            width - 2.0 * PAD,
            NOTICE_H - 2.0,
        )
    });
    let done = Rect::new(
        panel.x + PAD,
        panel.bottom() - FOOT_H - PAD / 2.0,
        width - 2.0 * PAD,
        FOOT_H - 4.0,
    );
    Geometry {
        panel,
        tabs,
        viewport,
        cols,
        cell_w,
        visible_rows,
        notice_rect,
        done,
    }
}

/// 一页最多需要几行（取各页最大值，所以换页时面板高度不跳）。
pub(super) fn max_rows(cols: usize) -> usize {
    TABS.iter()
        .map(|t| t.1.len().div_ceil(cols))
        .max()
        .unwrap_or(1)
}

pub(super) fn label(f: Field) -> String {
    FIELDS
        .iter()
        .find(|x| x.0 == f)
        .map_or_else(String::new, |x| crate::i18n::tr(x.1))
}
