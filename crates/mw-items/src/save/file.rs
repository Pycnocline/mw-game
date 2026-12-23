//! 单机 `player.json` v1 的外层：模式名加生存、创造两份玩家物品。
//!
//! 内层沿用 [`player_to_json`]，外层字段不变，旧档直接可读。模式名是否合法由调用方判断。

use super::{player_from_json, player_to_json};
use crate::{ItemRegistry, PlayerInv, PlayerProgress};
use serde_json::{json, Value};

/// 外层读取失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum PlayerFileError {
    /// 不是合法 JSON，或内层物品无法还原。
    Corrupt(String),
    /// 缺少必需字段，附字段名。
    MissingField(String),
    /// 当前物品表缺少的稳定物品键。
    MissingItem(String),
}

/// 编码外层。`mode` 是当前模式的稳定名字。
pub fn player_file_to_json(
    reg: &ItemRegistry,
    mode: &str,
    survival: &PlayerInv,
    creative: &PlayerInv,
) -> String {
    player_file_with_progress_to_json(reg, mode, survival, creative, PlayerProgress::default())
}

/// 编码外层并按需写入可选的 [`PlayerProgress`]（全零时省略该字段以保持旧档格式）。
pub fn player_file_with_progress_to_json(
    reg: &ItemRegistry,
    mode: &str,
    survival: &PlayerInv,
    creative: &PlayerInv,
    progress: PlayerProgress,
) -> String {
    let mut obj = json!({
        "version": 1,
        "mode": mode,
        "survival": player_to_json(reg, survival),
        "creative": player_to_json(reg, creative),
    });
    if !progress.is_default() {
        obj["progress"] = serde_json::to_value(progress).expect("玩家历练进度可序列化");
    }
    obj.to_string()
}

/// 解码外层，返回模式名、生存背包和创造背包。
pub fn player_file_from_json(
    reg: &ItemRegistry,
    text: &str,
) -> Result<(String, PlayerInv, PlayerInv), PlayerFileError> {
    let (mode, survival, creative, _) = player_file_with_progress_from_json(reg, text)?;
    Ok((mode, survival, creative))
}

/// 解码外层并返回可选的 [`PlayerProgress`]（旧档无 `progress` 字段时读作全零）。
pub fn player_file_with_progress_from_json(
    reg: &ItemRegistry,
    text: &str,
) -> Result<(String, PlayerInv, PlayerInv, PlayerProgress), PlayerFileError> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| PlayerFileError::Corrupt(e.to_string()))?;
    let field = |name: &str| {
        v[name]
            .as_str()
            .ok_or_else(|| PlayerFileError::MissingField(name.to_owned()))
    };
    let mode = field("mode")?.to_owned();
    let load = |name: &str| {
        let raw = field(name)?;
        player_from_json(reg, raw).map_err(|e| {
            missing_item(raw, reg).map_or_else(
                || PlayerFileError::Corrupt(e.to_string()),
                PlayerFileError::MissingItem,
            )
        })
    };
    let (survival, creative) = (load("survival")?, load("creative")?);
    let progress = match v.get("progress") {
        None | Some(Value::Null) => PlayerProgress::default(),
        Some(raw) => serde_json::from_value(raw.clone())
            .map_err(|e| PlayerFileError::Corrupt(e.to_string()))?,
    };
    Ok((mode, survival, creative, progress))
}

// 只在反序列化失败时检查实际槽位，避免解析或匹配底层错误文案。
fn missing_item(raw: &str, items: &ItemRegistry) -> Option<String> {
    let data: Value = serde_json::from_str(raw).ok()?;
    for section in [
        "inv", "upgrades", "back", "pack", "off", "trinkets", "armor",
    ] {
        let Some(slots) = data[section]["slots"].as_array() else {
            continue;
        };
        for key in slots.iter().filter_map(|slot| slot["item"].as_str()) {
            if items.id(key).is_none() {
                return Some(key.to_owned());
            }
        }
    }
    None
}
