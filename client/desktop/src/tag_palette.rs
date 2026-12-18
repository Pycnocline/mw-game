//! 从材质包的 `models/tags.json` 读出标签界面的调色板。
#![allow(dead_code)] // 打标机的右键入口接入后即用上，见 PR 说明。
//! 图标和颜色的个数以文件为准，这里不写死。

use mw_ui::TagPalette;

/// 解析 `tags.json`。颜色是 `#rrggbb`，不合格的整份文件按错误处理。
pub fn parse(json: &str) -> Result<TagPalette, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let icons = v["icons"].as_array().ok_or("缺少 icons")?.len();
    let colors = v["colors"]
        .as_array()
        .ok_or("缺少 colors")?
        .iter()
        .map(|c| hex(c.as_str().unwrap_or("")))
        .collect::<Option<Vec<_>>>()
        .ok_or("颜色不是 #rrggbb")?;
    let icons = u16::try_from(icons).map_err(|_| "图标太多")?;
    Ok(TagPalette { icons, colors })
}

fn hex(s: &str) -> Option<[u8; 3]> {
    let s = s.strip_prefix('#').filter(|s| s.len() == 6)?;
    let n = u32::from_str_radix(s, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_pack_palette_parses() {
        let p = parse(include_str!(
            "../../../assets/packs/default/models/tags.json"
        ))
        .unwrap();
        assert!(p.icons >= 1 && !p.colors.is_empty());
        assert_eq!(hex("#e8504a"), Some([0xe8, 0x50, 0x4a]));
    }

    #[test]
    fn bad_color_is_an_error() {
        assert!(parse(r##"{"icons":["a"],"colors":["red"]}"##).is_err());
    }
}
