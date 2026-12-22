//! 界面外观的唯一出处：经典浅灰、现代亮、现代暗。窗口只用 [`crate::theme`] 的
//! 颜色名画；画到带外观的 [`DrawList`] 上时，在这里换成对应配色。
//! 快捷栏、准星和提示框用 [`Look::Raw`]，不换色。

use crate::draw::Color;
use crate::pixel::{RAISED, SUNKEN};
use crate::theme::*;

/// 浅灰底上的正文与次要文字。
pub const INK: Color = Color::rgb(0x2b2e35);
pub const INK_DIM: Color = Color::rgb(0x44474f);
pub const BAD_INK: Color = Color::rgb(0x8f1d19);
pub const GOOD_INK: Color = Color::rgb(0x1d5c27);
/// 条带、未选中页签一类的次级底色。
pub const BAND: Color = Color::rgb(0x9a9da5);
pub const SLOT_LIT: Color = Color::rgb(0xbfc2ca);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// 按调用方给的颜色原样画。
    #[default]
    Raw,
    /// 浅灰立体边框、凹陷格子。
    Classic,
    /// 扁平浅色。
    Light,
    /// 扁平深色。
    Dark,
}

/// 一套外观的颜色。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub panel: Color,
    pub well: Color,
    pub well_hover: Color,
    pub button: Color,
    pub band: Color,
    pub edge: Color,
    pub border: Color,
    pub ink: Color,
    pub dim: Color,
    pub accent: Color,
    pub good: Color,
    pub warn: Color,
    pub energy_ink: Color,
}

const CLASSIC: Palette = Palette {
    panel: RAISED.fill,
    well: SUNKEN.fill,
    well_hover: SLOT_LIT,
    button: RAISED.fill,
    band: BAND,
    edge: Color::rgb(0x44474f),
    border: Color::rgb(0x6d7078),
    ink: INK,
    dim: INK_DIM,
    accent: INK,
    good: GOOD_INK,
    warn: BAD_INK,
    energy_ink: Color::rgb(0x5c4200),
};
const LIGHT: Palette = Palette {
    panel: Color::rgb(0xf2f1ed),
    well: Color::rgb(0xdcdad3),
    well_hover: Color::rgb(0xcbc8be),
    button: Color::rgb(0xffffff),
    band: Color::rgb(0xe8e6e0),
    edge: Color::rgb(0x9b988f),
    border: Color::rgb(0xb9b6ad),
    ink: Color::rgb(0x1c1e22),
    dim: Color::rgb(0x50545c),
    accent: Color::rgb(0x1a62c6),
    good: Color::rgb(0x17642a),
    warn: Color::rgb(0xa5201b),
    energy_ink: Color::rgb(0x7a5200),
};
const DARK: Palette = Palette {
    panel: Color::rgb(0x1b2128),
    well: Color::rgb(0x10151a),
    well_hover: Color::rgb(0x2a3540),
    button: Color::rgb(0x2b343e),
    band: Color::rgb(0x242c35),
    edge: Color::rgb(0x0b0e11),
    border: Color::rgb(0x3d4954),
    ink: Color::rgb(0xeceae3),
    dim: Color::rgb(0xa9b4bd),
    accent: Color::rgb(0x4fd1c5),
    good: Color::rgb(0x7fd68c),
    warn: Color::rgb(0xff8a84),
    energy_ink: Color::rgb(0xf0c04a),
};

impl Look {
    /// 这套外观的颜色；[`Look::Raw`] 没有。
    pub fn palette(self) -> Option<Palette> {
        match self {
            Look::Raw => None,
            Look::Classic => Some(CLASSIC),
            Look::Light => Some(LIGHT),
            Look::Dark => Some(DARK),
        }
    }

    /// 扁平外观：单色细边，不画斜面。
    pub fn flat(self) -> bool {
        matches!(self, Look::Light | Look::Dark)
    }

    pub(crate) fn text(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            TEXT | INK => p.ink,
            TEXT_DIM | INK_DIM => p.dim,
            ACCENT | ACCENT_DIM | CYAN => p.accent,
            WARN | BAD_INK => p.warn,
            GOOD | GOOD_INK => p.good,
            ENERGY => p.energy_ink,
            other => other,
        }
    }

    pub(crate) fn fill(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            PANEL | STEEL => p.panel,
            SLOT | WELL => p.well,
            SLOT_HOVER | WELL_HOVER => p.well_hover,
            STEEL_DARK | PANEL_LIGHT => p.band,
            c if !self.flat() => c,
            c if c == RAISED.fill => p.panel,
            c if c == SUNKEN.fill => p.well,
            SLOT_LIT => p.well_hover,
            BAND => p.band,
            INK => p.ink,
            INK_DIM | TEXT => p.dim,
            other => other,
        }
    }

    pub(crate) fn frame(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            PANEL_EDGE | STEEL_DARK => p.edge,
            PANEL_LIGHT | STEEL_LIGHT => p.border,
            CYAN_DIM => {
                if self.flat() {
                    p.accent
                } else {
                    RAISED.light
                }
            }
            INK => p.ink,
            other => other,
        }
    }
}
