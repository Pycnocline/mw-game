//! 内容分片到底座分类注册表的适配器。

use mw_content::Shard;
use mw_runtime::{BuildError, Builder};
use std::collections::BTreeMap;

/// 底座内置认领的七类标准内容种类。
pub const STANDARD_KINDS: [&str; 7] = [
    "block", "item", "fluid", "material", "entity", "data", "trigger",
];

/// 按内容种类统计的分片认领结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShardClaims {
    /// 提交的分片条目数，包含冻结时由同类内建定义提供的条目。
    pub total: usize,
    /// 各类别提交的条目计数。
    pub by_kind: BTreeMap<String, usize>,
}

/// 声明全部标准内容种类并将分片中的条目按 `kind` 写入底座注册表。
pub fn register_shards(b: &mut Builder, shards: &[Shard]) -> Result<ShardClaims, BuildError> {
    let reg = b.registry();
    for kind in STANDARD_KINDS {
        reg.kind(kind);
    }
    let mut claims = ShardClaims::default();
    for shard in shards {
        for entry in &shard.entries {
            reg.shard_id(&entry.kind, &entry.id)?;
            claims.total += 1;
            *claims.by_kind.entry(entry.kind.clone()).or_insert(0) += 1;
        }
    }
    Ok(claims)
}
