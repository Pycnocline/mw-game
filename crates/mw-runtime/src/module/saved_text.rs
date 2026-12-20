//! `SavedPacks` 的有序迭代与稳定文本编解码（供 `WorldMeta::records` 持久化使用）。

use super::manifest::{valid_id, SavedPacks, SemVer};
use std::collections::BTreeMap;

/// `WorldMeta::records` 中记录单机/跨宿主已装玩法包的键名。
pub const SAVED_PACKS_RECORD_KEY: &str = "packs";

impl SavedPacks {
    /// 合并两个宿主留下的版本记录。对同名包保留较新版本，防止旧快照绕过降级检查。
    pub fn merge_history(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        for (id, &version) in &other.packs {
            let existing = merged.packs.entry(id.clone()).or_insert(version);
            *existing = (*existing).max(version);
        }
        merged
    }

    /// 按标识升序遍历已记录的玩法包及版本（含休眠包）。
    pub fn iter(&self) -> impl Iterator<Item = (&str, SemVer)> {
        self.packs.iter().map(|(k, &v)| (k.as_str(), v))
    }

    /// 编码为稳定的逗号分隔文本（`id@major.minor.patch`），空列表编码为空串。
    pub fn encode_text(&self) -> String {
        self.packs
            .iter()
            .map(|(id, v)| format!("{id}@{v}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// 从逗号分隔文本解码，拒绝非法标识、非法版本或重复条目。
    pub fn decode_text(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let mut packs = BTreeMap::new();
        if trimmed.is_empty() {
            return Ok(Self { packs });
        }
        for item in trimmed.split(',') {
            let entry = item.trim();
            let (id, ver_str) = entry
                .split_once('@')
                .ok_or_else(|| format!("玩法包记录格式无效：{entry}"))?;
            if !valid_id(id, false) {
                return Err(format!("玩法包标识无效：{id}"));
            }
            let ver = parse_semver(ver_str)?;
            if packs.insert(id.to_owned(), ver).is_some() {
                return Err(format!("玩法包记录重复：{id}"));
            }
        }
        Ok(Self { packs })
    }
}

fn parse_semver(text: &str) -> Result<SemVer, String> {
    let mut parts = text.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(|| format!("版本号无效：{text}"))?;
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(|| format!("版本号无效：{text}"))?;
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(|| format!("版本号无效：{text}"))?;
    if parts.next().is_some() {
        return Err(format!("版本号无效：{text}"));
    }
    Ok(SemVer::new(major, minor, patch))
}

#[test]
fn history_keeps_both_hosts_and_never_downgrades() {
    let local = SavedPacks::decode_text("combat@0.2.1,farm@0.2.0").unwrap();
    let remote = SavedPacks::decode_text("combat@0.2.0,vault@0.2.0").unwrap();
    let merged = local.merge_history(&remote);
    assert_eq!(merged, remote.merge_history(&local));
    assert_eq!(merged.encode_text(), "combat@0.2.1,farm@0.2.0,vault@0.2.0");
}
