//! 内容分片格式与加载器：按任务组读取分片 JSON，校验全局唯一标识并与预期清单核对。

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

/// 内容分片相对于包根目录的默认存放目录。
pub const SHARD_DIR: &str = "data/shards";

const PLAN_JSON: &str = include_str!("../data/shard-plan.json");
const VALID_KINDS: [&str; 7] = [
    "block", "item", "fluid", "material", "entity", "data", "trigger",
];

/// 单个任务组的内容分片数据。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shard {
    /// 任务分组编号，例如 `"bio-crop-crossing"`。
    pub group: String,
    /// 该分组声明的全部内容条目。
    pub entries: Vec<ShardEntry>,
}

/// 分片内的单条内容数据。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShardEntry {
    /// 全局稳定标识，例如 `"base:crop_wheat"`，必须符合登记册命名约定。
    pub id: String,
    /// 所属内容种类：`block`/`item`/`fluid`/`material`/`entity`/`data`/`trigger`。
    pub kind: String,
    /// 所属档位（可选）。
    #[serde(default)]
    pub tier: Option<u8>,
    /// 数值是否来自暂定或提议阶段。
    #[serde(default)]
    pub provisional: bool,
    /// 各分片约定的扩展字段；配方写入 `fields.recipes`。
    #[serde(default)]
    pub fields: BTreeMap<String, serde_json::Value>,
}

/// 加载或核对内容分片时发生的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShardError {
    /// JSON 解析失败或结构、种类字段非法。
    Parse(String),
    /// 条目标识不符合 `base:` 或 `material:` 命名规范。
    BadId(String),
    /// 分片内或跨分片存在重复的条目标识。
    DuplicateId {
        /// 重复的标识。
        id: String,
        /// 所属分片名；跨分片冲突时包含两个分片名。
        group: String,
    },
    /// 请求的分片分组不在 `data/shard-plan.json` 中。
    UnknownGroup(String),
    /// 读取分片目录或文件时发生 I/O 错误。
    Io(String),
}

impl fmt::Display for ShardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "分片解析失败: {msg}"),
            Self::BadId(id) => write!(f, "非法内容标识: {id}"),
            Self::DuplicateId { id, group } => write!(f, "重复内容标识 {id}（分片 {group}）"),
            Self::UnknownGroup(group) => write!(f, "未知分片分组: {group}"),
            Self::Io(msg) => write!(f, "分片读取失败: {msg}"),
        }
    }
}

impl std::error::Error for ShardError {}

/// 实际分片与预期清单的覆盖差异，各项均按字典序排列。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coverage {
    /// 预期清单有但分片缺少的标识。
    pub missing: Vec<String>,
    /// 分片有但预期清单未列出的多余标识。
    pub extra: Vec<String>,
}

fn valid_id(id: &str) -> bool {
    if let Some(key) = id.strip_prefix("material:") {
        return !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase());
    }
    let Some(key) = id.strip_prefix("base:") else {
        return false;
    };
    key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.split('_').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// 解析并校验单个分片 JSON，组内出现重复 `id` 返回 `DuplicateId`。
pub fn load_shard(json: &str) -> Result<Shard, ShardError> {
    let shard: Shard = serde_json::from_str(json).map_err(|e| ShardError::Parse(e.to_string()))?;
    if shard.group.trim().is_empty() {
        return Err(ShardError::Parse("分片 group 不能为空".into()));
    }
    let mut seen = BTreeSet::new();
    for entry in &shard.entries {
        if !valid_id(&entry.id) {
            return Err(ShardError::BadId(entry.id.clone()));
        }
        if !VALID_KINDS.contains(&entry.kind.as_str()) {
            return Err(ShardError::Parse(format!(
                "条目 {} 的 kind 非法: {}",
                entry.id, entry.kind
            )));
        }
        if !seen.insert(&entry.id) {
            return Err(ShardError::DuplicateId {
                id: entry.id.clone(),
                group: shard.group.clone(),
            });
        }
    }
    Ok(shard)
}

/// 读取 `dir/*/shard.json`，按目录名升序校验并返回；跨分片重复 `id` 报告两个分片名。
pub fn load_dir(dir: &Path) -> Result<Vec<Shard>, ShardError> {
    let read_err = |e: std::io::Error| ShardError::Io(format!("{}: {e}", dir.display()));
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(read_err)? {
        let entry = entry.map_err(read_err)?;
        let shard_path = entry.path().join("shard.json");
        if shard_path.is_file() {
            paths.push((entry.file_name().to_string_lossy().into_owned(), shard_path));
        }
    }
    paths.sort_by(|a, b| a.0.cmp(&b.0));

    let mut shards = Vec::with_capacity(paths.len());
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    for (dir_name, path) in paths {
        let text = fs::read_to_string(&path)
            .map_err(|e| ShardError::Io(format!("{}: {e}", path.display())))?;
        let shard = load_shard(&text)?;
        if shard.group != dir_name {
            return Err(ShardError::Parse(format!(
                "分片目录 {dir_name} 与 group 字段 {} 不符",
                shard.group
            )));
        }
        for entry in &shard.entries {
            if let Some(prev) = owners.insert(entry.id.clone(), shard.group.clone()) {
                return Err(ShardError::DuplicateId {
                    id: entry.id.clone(),
                    group: format!("{prev}, {}", shard.group),
                });
            }
        }
        shards.push(shard);
    }
    Ok(shards)
}

/// 核对分片条目与预期清单，返回排序后的缺少与多余标识。
pub fn coverage(shard: &Shard, expected: &[String]) -> Coverage {
    let want: BTreeSet<&str> = expected.iter().map(String::as_str).collect();
    let have: BTreeSet<&str> = shard.entries.iter().map(|e| e.id.as_str()).collect();
    let missing = want.difference(&have).map(|s| (*s).to_owned()).collect();
    let extra = have.difference(&want).map(|s| (*s).to_owned()).collect();
    Coverage { missing, extra }
}

/// 查询 `data/shard-plan.json` 中指定分组的预期标识列表。
pub fn shard_plan(group: &str) -> Result<Vec<String>, ShardError> {
    let plan: BTreeMap<String, Vec<String>> =
        serde_json::from_str(PLAN_JSON).map_err(|e| ShardError::Parse(e.to_string()))?;
    plan.get(group)
        .cloned()
        .ok_or_else(|| ShardError::UnknownGroup(group.to_owned()))
}
