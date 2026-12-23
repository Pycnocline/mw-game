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
    pub accent_dim: Color,
    pub good: Color,
    pub warn: Color,
    pub energy_ink: Color,
    pub plate: Color,
    pub plate_edge: Color,
    pub plate_ink: Color,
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
    accent_dim: Color::rgb(0x52565f),
    good: GOOD_INK,
    warn: BAD_INK,
    energy_ink: Color::rgb(0x5c4200),
    plate: Color::rgb(0xb8aa7a),
    plate_edge: Color::rgb(0x6d7078),
    plate_ink: INK,
};
const LIGHT: Palette = Palette {
    panel: Color::rgb(0xf2f1ed),
    well: Color::rgb(0xdcdad3),
    well_hover: Color::rgb(0xcbc8be),
    button: Color::rgb(0xffffff),
    band: Color::rgb(0xe3e0d8),
    edge: Color::rgb(0x9b988f),
    border: Color::rgb(0xb9b6ad),
    ink: Color::rgb(0x1c1e22),
    dim: Color::rgb(0x50545c),
    accent: Color::rgb(0x1a62c6),
    accent_dim: Color::rgb(0x5a8ad0),
    good: Color::rgb(0x17642a),
    warn: Color::rgb(0xa5201b),
    energy_ink: Color::rgb(0x7a5200),
    plate: Color::rgb(0xe8deb8),
    plate_edge: Color::rgb(0xb8a870),
    plate_ink: Color::rgb(0x3f3314),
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
    accent_dim: Color::rgb(0x277d75),
    good: Color::rgb(0x7fd68c),
    warn: Color::rgb(0xff8a84),
    energy_ink: Color::rgb(0xf0c04a),
    plate: Color::rgb(0x5c5132),
    plate_edge: Color::rgb(0x9c8b56),
    plate_ink: Color::rgb(0xf4ecd0),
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
            PLATE_TEXT => p.plate_ink,
            other => other,
        }
    }

    pub(crate) fn fill(self, c: Color) -> Color {
        let Some(p) = self.palette() else { return c };
        match c {
            PANEL | STEEL => p.panel,
            PANEL_EDGE => p.edge,
            SLOT | WELL => p.well,
            SLOT_HOVER | WELL_HOVER => p.well_hover,
            STEEL_DARK | PANEL_LIGHT => p.band,
            STEEL_LIGHT => p.border,
            ACCENT | CYAN => p.accent,
            ACCENT_DIM | CYAN_DIM => p.accent_dim,
            PLATE => p.plate,
            TIP_BG => p.panel.with_alpha(TIP_BG.3),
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
            ACCENT | CYAN => p.accent,
            ACCENT_DIM => p.accent_dim,
            CYAN_DIM => {
                if self.flat() {
                    p.accent
                } else {
                    RAISED.light
                }
            }
            PLATE_EDGE => p.plate_edge,
            INK | TEXT => p.ink,
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color) -> f32 {
        let ch = |v: u8| {
            let x = v as f32 / 255.0;
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn light_fill_remaps_edge_accent_and_steel_tokens() {
        let p = Look::Light.palette().unwrap();
        assert_eq!(Look::Light.fill(PANEL_EDGE), p.edge);
        assert_ne!(Look::Light.fill(PANEL_EDGE), PANEL_EDGE);
        assert_eq!(Look::Light.fill(ACCENT), p.accent);
        assert_eq!(Look::Light.fill(ACCENT_DIM), p.accent_dim);
        assert_eq!(Look::Light.fill(STEEL_LIGHT), p.border);
        assert_eq!(Look::Light.fill(CYAN), p.accent);
        assert_eq!(Look::Light.fill(CYAN_DIM), p.accent_dim);
        assert_eq!(Look::Light.fill(PLATE), p.plate);
        assert_eq!(Look::Light.frame(ACCENT), p.accent);
        assert_eq!(Look::Light.frame(TEXT), p.ink);
        assert_ne!(
            Look::Light.fill(PANEL_LIGHT),
            Look::Light.fill(PANEL),
            "选中底色与主面板应有明暗层级"
        );
    }

    #[test]
    fn raw_look_leaves_all_tokens_untouched() {
        for c in [
            PANEL,
            PANEL_EDGE,
            PANEL_LIGHT,
            ACCENT,
            ACCENT_DIM,
            STEEL,
            STEEL_LIGHT,
            CYAN,
            TIP_BG,
        ] {
            assert_eq!(Look::Raw.fill(c), c);
            assert_eq!(Look::Raw.frame(c), c);
            assert_eq!(Look::Raw.text(c), c);
        }
    }

    #[test]
    fn all_non_raw_palettes_have_readable_contrast() {
        for look in [Look::Classic, Look::Light, Look::Dark] {
            let p = look.palette().unwrap();
            assert!(contrast(p.ink, p.panel) >= 4.5, "{look:?} ink/panel");
            assert!(contrast(p.dim, p.panel) >= 4.0, "{look:?} dim/panel");
            assert!(contrast(p.accent, p.panel) >= 4.5, "{look:?} accent/panel");
            assert!(contrast(p.ink, p.band) >= 4.5, "{look:?} ink/band");
            assert!(contrast(p.ink, p.well) >= 4.0, "{look:?} ink/well");
            assert!(contrast(p.plate_ink, p.plate) >= 4.5, "{look:?} plate");
        }
    }
}
