//! 一致快照读盘、世代校验重试及 `drops` / `base-drops` 过渡存档选择。
//!
//! 发布端所有读盘均先将必要文件复制到独立临时目录再校验与还原，绝不修改源存档。

mod drops;
pub(crate) use drops::is_drops_disabled;

use anyhow::{anyhow, ensure, Context, Result};
use aws_lc_rs::digest::{Context as Sha256, SHA256};
use drops::{read_drops_and_items, read_drops_and_items_gen, STATE_FILES};
use mw_mod_drops::DropsSnapshot;
use mw_save::{DirStore, WorldMeta};
use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const REGION_SIZE: i32 = 8;

/// 读盘发布选项：支持显式停用模块与世代冲突重试次数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishOptions {
    /// 不得加载或发布的模块标识集合（例如 `"base:drops"`）。
    pub disabled_modules: BTreeSet<String>,
    /// 检测到读盘前后世代变化时的最大重试次数。
    pub max_retries: usize,
}

impl Default for PublishOptions {
    fn default() -> Self {
        Self {
            disabled_modules: BTreeSet::new(),
            max_retries: 5,
        }
    }
}

impl PublishOptions {
    /// 标记指定模块在本次读盘发布中处于停用状态。
    pub fn disable_module(&mut self, id: impl Into<String>) -> &mut Self {
        self.disabled_modules.insert(id.into());
        self
    }
}

/// 经同一世代快照校验后的存档视图，供静态发布或实时权威服务端装载。
pub struct ConsistentSave {
    /// 通过校验的世界元数据。
    pub meta: WorldMeta,
    /// 按 `world.txt` 名称表顺序构建的方块注册表。
    pub blocks: Registry,
    /// 本次读取并验证的区块集合。
    pub chunks: BTreeMap<ChunkPos, Chunk>,
    /// 当前活跃且未停用的掉落物快照。
    pub drops: DropsSnapshot,
    /// 已声明的稳定物品名称表（来自 `items.names` 或 `runtime-meta` 持久表）。
    pub item_names: Vec<String>,
}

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
            matches!(version, 1 | 2),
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

fn region_files(positions: &BTreeSet<ChunkPos>) -> BTreeSet<String> {
    positions
        .iter()
        .map(|p| {
            format!(
                "r.{}.{}.{}.mwr",
                p.x.div_euclid(REGION_SIZE),
                p.y.div_euclid(REGION_SIZE),
                p.z.div_euclid(REGION_SIZE)
            )
        })
        .collect()
}

fn feed_file(hasher: &mut Sha256, dir: &Path, name: &str) -> Result<()> {
    let path = dir.join(name);
    hasher.update(name.as_bytes());
    hasher.update(&[0]);
    if !path.try_exists()? {
        hasher.update(&[0]);
        return Ok(());
    }
    let bytes = fs::read(&path)?;
    hasher.update(&[1]);
    hasher.update(&(bytes.len() as u64).to_le_bytes());
    hasher.update(&bytes);
    Ok(())
}

pub(crate) fn is_generational(dir: &Path) -> Result<bool> {
    let path = dir.join("world.txt");
    if !path.try_exists()? {
        return Ok(false);
    }
    Ok(mw_save::is_generational_stub(&fs::read_to_string(path)?))
}

fn manifest_names(dir: &Path) -> Result<Vec<String>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if let Some(n) = name
            .strip_prefix("save.")
            .and_then(|s| s.strip_suffix(".manifest"))
            .and_then(|s| s.parse::<u64>().ok())
        {
            items.push((n, name));
        }
    }
    items.sort_by_key(|(n, _)| *n);
    Ok(items.into_iter().map(|(_, name)| name).collect())
}

fn generation_digest(dir: &Path, regions: &BTreeSet<String>) -> Result<[u8; 32]> {
    let mut hasher = Sha256::new(&SHA256);
    feed_file(&mut hasher, dir, "world.txt")?;
    hasher.update(&[u8::from(dir.join("migrate.journal").try_exists()?)]);
    if is_generational(dir)? {
        let manifests = manifest_names(dir)?;
        hasher.update(&(manifests.len() as u64).to_le_bytes());
        for name in manifests {
            feed_file(&mut hasher, dir, &name)?;
        }
        return Ok(hasher.finish().as_ref().try_into()?);
    }
    for name in STATE_FILES {
        feed_file(&mut hasher, dir, &format!("state.{name}.mws"))?;
    }
    for file in regions {
        feed_file(&mut hasher, dir, file)?;
    }
    Ok(hasher.finish().as_ref().try_into()?)
}

pub(super) fn copy_if_exists(src_dir: &Path, dst_dir: &Path, name: &str) -> Result<bool> {
    let src = src_dir.join(name);
    if !src.try_exists()? {
        return Ok(false);
    }
    let dst = dst_dir.join(name);
    fs::copy(&src, &dst)?;
    // 保留源修改时间，供 drops 与 runtime-meta 并存时比较先后。
    if let Ok(mtime) = fs::metadata(&src).and_then(|m| m.modified()) {
        if let Ok(file) = fs::OpenOptions::new().write(true).open(&dst) {
            let _ = file.set_modified(mtime);
        }
    }
    Ok(true)
}

fn attempt_read(
    dir: &Path,
    positions: &BTreeSet<ChunkPos>,
    regions: &BTreeSet<String>,
    opts: &PublishOptions,
) -> Result<ConsistentSave> {
    if is_generational(dir)? {
        ensure!(
            !dir.join("migrate.journal").try_exists()?,
            "save has pending migration journal"
        );
        let meta = mw_save::read_world_meta(dir)?;
        validate_save_metadata(dir, &meta)?;
        let blocks = block_registry(meta.names.names().iter().map(String::as_str))?;
        let mut store = DirStore::open_readonly(dir, &blocks)?;
        let mut chunks = BTreeMap::new();
        for &pos in positions {
            if let Some(chunk) = store.read_checked(pos)? {
                chunks.insert(pos, chunk);
            }
        }
        let (drops, item_names) = read_drops_and_items_gen(&mut store, &meta, opts)?;
        return Ok(ConsistentSave {
            meta,
            blocks,
            chunks,
            drops,
            item_names,
        });
    }
    let temp = tempfile::tempdir()?;
    ensure!(
        copy_if_exists(dir, temp.path(), "world.txt")?,
        "missing world.txt"
    );
    ensure!(
        !dir.join("migrate.journal").try_exists()?,
        "save has pending migration journal"
    );
    for name in STATE_FILES {
        copy_if_exists(dir, temp.path(), &format!("state.{name}.mws"))?;
    }
    for file in regions {
        copy_if_exists(dir, temp.path(), file)?;
    }
    let meta = WorldMeta::from_text(&fs::read_to_string(temp.path().join("world.txt"))?)?;
    validate_save_metadata(temp.path(), &meta)?;
    let blocks = block_registry(meta.names.names().iter().map(String::as_str))?;
    let store = DirStore::open(temp.path(), &blocks)?;
    let mut chunks = BTreeMap::new();
    for &pos in positions {
        if let Some(chunk) = store.read_checked(pos)? {
            chunks.insert(pos, chunk);
        }
    }
    let (drops, item_names) = read_drops_and_items(temp.path(), &meta, opts)?;
    Ok(ConsistentSave {
        meta,
        blocks,
        chunks,
        drops,
        item_names,
    })
}

/// 在不改动源存档的前提下读取同一世代的一致快照；检测到跨代写入则自动重试。
pub fn load_consistent_save(
    dir: &Path,
    positions: &BTreeSet<ChunkPos>,
    opts: &PublishOptions,
) -> Result<ConsistentSave> {
    load_consistent_save_with_hook(dir, positions, opts, |_| Ok(()))
}

/// 与 [`load_consistent_save`] 相同，但在每次快照读取后、世代复核前触发 `after_read` 钩子。
pub fn load_consistent_save_with_hook(
    dir: &Path,
    positions: &BTreeSet<ChunkPos>,
    opts: &PublishOptions,
    mut after_read: impl FnMut(usize) -> Result<()>,
) -> Result<ConsistentSave> {
    let regions = region_files(positions);
    let mut last_err = None;
    for attempt in 0..=opts.max_retries {
        let before = generation_digest(dir, &regions)?;
        let read_result = attempt_read(dir, positions, &regions, opts);
        after_read(attempt)?;
        let after = generation_digest(dir, &regions)?;
        if before != after {
            last_err = Some(anyhow!("save changed concurrently across retries"));
            continue;
        }
        return read_result;
    }
    Err(last_err.unwrap_or_else(|| anyhow!("save changed concurrently across retries")))
}
