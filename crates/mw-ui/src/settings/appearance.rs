//! 界面风格与明暗。风格默认跟随材质包（`pack.json` 的 `ui_theme`），明暗只
//! 用于现代扁平；经典浅灰只有一套。

use super::{Field, Settings};
use crate::skin::Look;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiStyle {
    #[default]
    Auto,
    Modern,
    Classic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiBrightness {
    #[default]
    System,
    Light,
    Dark,
}

const STYLES: [UiStyle; 3] = [UiStyle::Auto, UiStyle::Modern, UiStyle::Classic];
const BRIGHTNESS: [UiBrightness; 3] = [
    UiBrightness::System,
    UiBrightness::Light,
    UiBrightness::Dark,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub style: UiStyle,
    pub brightness: UiBrightness,
    /// 当前材质包声明自带现代界面。由宿主填，不存盘。
    #[serde(skip)]
    pub pack_modern: bool,
    /// 系统处于深色模式。由宿主填，不存盘。
    #[serde(skip)]
    pub system_dark: bool,
}

impl Appearance {
    fn modern(self) -> bool {
        match self.style {
            UiStyle::Auto => self.pack_modern,
            UiStyle::Modern => true,
            UiStyle::Classic => false,
        }
    }

    pub fn look(self) -> Look {
        let dark = match self.brightness {
            UiBrightness::System => self.system_dark,
            UiBrightness::Light => false,
            UiBrightness::Dark => true,
        };
        match (self.modern(), dark) {
            (false, _) => Look::Classic,
            (true, false) => Look::Light,
            (true, true) => Look::Dark,
        }
    }

    /// 滑块位置；不归这里管的字段返回 `None`。
    pub(super) fn fraction(&self, f: Field) -> Option<f32> {
        let at = match f {
            Field::UiStyle => STYLES.iter().position(|s| *s == self.style),
            Field::UiBrightness => BRIGHTNESS.iter().position(|b| *b == self.brightness),
            _ => return None,
        };
        Some(at.unwrap_or(0) as f32 / 2.0)
    }

    /// 按滑块位置写入，返回字段是否归这里管。
    pub(super) fn set_fraction(&mut self, f: Field, t: f32) -> bool {
        let at = ((t * 2.0).round() as usize).min(2);
        match f {
            Field::UiStyle => self.style = STYLES[at],
            Field::UiBrightness => self.brightness = BRIGHTNESS[at],
            _ => return false,
        }
        true
    }

    pub(super) fn value_text(&self, f: Field) -> Option<String> {
        let key = match f {
            Field::UiStyle => match self.style {
                UiStyle::Auto => "settings.val.ui_auto",
                UiStyle::Modern => "settings.val.ui_modern",
                UiStyle::Classic => "settings.val.ui_classic",
            },
            Field::UiBrightness if !self.modern() => "settings.val.ui_fixed",
            Field::UiBrightness => match self.brightness {
                UiBrightness::System => "settings.val.ui_system",
                UiBrightness::Light => "settings.val.ui_light",
                UiBrightness::Dark => "settings.val.ui_dark",
            },
            _ => return None,
        };
        Some(crate::i18n::tr(key))
    }
}

impl Settings {
    /// 窗口和菜单现在该用的外观。
    pub fn look(&self) -> Look {
        self.appearance.look()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_follows_the_pack_until_overridden() {
        let mut a = Appearance::default();
        assert_eq!(a.look(), Look::Classic);
        a.pack_modern = true;
        a.system_dark = true;
        assert_eq!(a.look(), Look::Dark);
        a.brightness = UiBrightness::Light;
        assert_eq!(a.look(), Look::Light);
        a.style = UiStyle::Classic;
        assert_eq!(a.look(), Look::Classic);
    }

    #[test]
    fn runtime_fields_are_not_saved() {
        let a = Appearance {
            pack_modern: true,
            style: UiStyle::Modern,
            ..Appearance::default()
        };
        let json = serde_json::to_string(&a).unwrap();
        let back: Appearance = serde_json::from_str(&json).unwrap();
        assert_eq!(back.style, UiStyle::Modern);
        assert!(!back.pack_modern);
    }
}
