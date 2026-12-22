//! 自带的两套材质包。存盘用名字，认不出的名字按经典版。

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum BlockPack {
    /// 16 像素颗粒感，配经典浅灰界面。
    #[default]
    Classic,
    /// 32 像素平滑明亮，配现代扁平界面。
    Modern,
}

impl BlockPack {
    /// 叠在默认包上面的目录名；经典版就是默认包本身。
    pub fn layer(self) -> Option<&'static str> {
        match self {
            Self::Classic => None,
            Self::Modern => Some("modern"),
        }
    }

    pub(super) fn label_key(self) -> &'static str {
        match self {
            Self::Classic => "settings.val.pack_classic",
            Self::Modern => "settings.val.pack_modern",
        }
    }

    pub(super) fn fraction(self) -> f32 {
        f32::from(u8::from(self == Self::Modern))
    }

    pub(super) fn at(fraction: f32) -> Self {
        if fraction < 0.5 {
            Self::Classic
        } else {
            Self::Modern
        }
    }
}

impl From<String> for BlockPack {
    fn from(name: String) -> Self {
        match name.as_str() {
            "modern" => Self::Modern,
            _ => Self::Classic,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Field, Settings};
    use super::*;

    #[test]
    fn the_choice_survives_the_slider_and_the_file() {
        let mut s = Settings::default();
        assert_eq!(s.block_pack, BlockPack::Classic);
        s.set_fraction(Field::BlockPack, 1.0);
        let saved = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(saved.block_pack, BlockPack::Modern);
        assert_eq!(saved.fraction(Field::BlockPack), 1.0);
    }

    #[test]
    fn unknown_and_missing_names_mean_classic() {
        for text in [r#"{"block_pack": "later"}"#, "{}"] {
            assert_eq!(
                Settings::from_json(text).unwrap().block_pack,
                BlockPack::Classic
            );
        }
    }
}
