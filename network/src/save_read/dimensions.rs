//! 额外维度记录的校验。联机读取器只装载主维度，但存档里声明的其他维度必须自洽，
//! 否则服务端会在不知情的情况下发布一份残缺的世界。

use anyhow::{anyhow, ensure, Result};
use mw_save::WorldMeta;
use mw_worldgen::dimension::{read_table, DimensionDef};
use std::collections::BTreeSet;

/// 与主维度相同的生成器版本白名单。
pub(super) fn version_supported(version: u32) -> bool {
    matches!(version, 1 | 2)
}

const FIELDS: [&str; 3] = ["generator.version", "generator.preset", "spawn"];

/// 读出并校验维度表，主维度在第一位。
///
/// 额外维度要求：标识合法且不重复、版本与预设齐全、版本受支持，存档须是分代清单格式
/// （额外维度的区域与状态文件靠清单里的维度命名空间区分，旧式平铺目录没有这一层），
/// 并且不存在没有被 `dimensions` 列出的 `dim.*` 孤儿记录。
pub(super) fn validate_dimensions(
    meta: &WorldMeta,
    generational: bool,
) -> Result<Vec<DimensionDef>> {
    let table = read_table(&meta.records, meta.spawn).map_err(|e| anyhow!(e))?;
    let extra = &table[1..];
    ensure!(
        extra.is_empty() || generational,
        "extra dimensions require a generational save"
    );
    for def in extra {
        ensure!(
            version_supported(def.pin.version),
            "unsupported generator.version for dimension {}: {}",
            def.id.as_str(),
            def.pin.version
        );
    }
    let slugs: BTreeSet<String> = extra.iter().map(|d| d.id.file_slug()).collect();
    for key in meta.records.keys() {
        let Some(rest) = key.strip_prefix("dim.") else {
            continue;
        };
        let known = rest
            .split_once('.')
            .is_some_and(|(slug, field)| slugs.contains(slug) && FIELDS.contains(&field));
        ensure!(known, "orphan dimension record: {key}");
    }
    Ok(table)
}
