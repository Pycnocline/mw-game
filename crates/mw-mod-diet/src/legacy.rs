//! 旧桌面 `diet.txt` 的一次性导入，解析逻辑即 [`PlayerDiet::from_text`]。

use crate::PlayerDiet;

/// 解析旧版 `diet.txt` 内容：“强度 饱腹值”，可带 `v1:` 扩展。
///
/// 损坏或不一致返回错误，调用方应拒开而不是部分覆盖。
pub fn import_legacy(text: &str) -> Result<PlayerDiet, String> {
    PlayerDiet::from_text(text.trim()).ok_or_else(|| "diet.txt 格式无效".to_string())
}
