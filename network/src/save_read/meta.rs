//! 存档元数据与方块注册表的只读校验。

use anyhow::{anyhow, ensure, Context, Result};
use mw_save::WorldMeta;
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::path::Path;

/// 根据 `world.txt` 名称表顺序重建只读方块注册表，首项必须为 `base:air`。
pub fn block_registry<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Registry> {
    let mut names = names.into_iter();
    ensure!(
        names.next() == Some("base:air"),
        "missing air in block table"
    );
    let mut blocks = Registry::new();
    for name in names {
        ensure!(!name.is_empty(), "empty block name");
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    Ok(blocks)
}

/// 按编号列出注册表里的方块名，没有定义的编号留空。
pub(crate) fn block_names(blocks: &Registry) -> Vec<String> {
    let name = |i| (blocks.def(BlockId(i as u32))).map_or_else(String::new, |d| d.name.clone());
    (0..blocks.len()).map(name).collect()
}

/// 校验存档元数据中的迁移日志与生成器版本钉扎记录。
pub fn validate_save_metadata(dir: &Path, meta: &WorldMeta) -> Result<()> {
    ensure!(
        !dir.join("migrate.journal").try_exists()?,
        "save has pending migration journal"
    );
    if let Some(raw) = meta.records.get("generator.version") {
        let version: u32 = raw
            .parse()
            .with_context(|| format!("invalid generator.version record: {raw}"))?;
        ensure!(version > 0, "generator.version must be greater than 0");
        ensure!(
            super::dimensions::version_supported(version),
            "unsupported generator.version: {version}"
        );
    }
    if let Some(preset) = meta.records.get("generator.preset") {
        ensure!(
            !preset.trim().is_empty(),
            "generator.preset must not be blank"
        );
    }
    Ok(())
}
