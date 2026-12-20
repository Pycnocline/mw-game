//! `drops` 与 `base-drops` 双槽过渡存档选择及停用模块保护。

use super::{copy_if_exists, PublishOptions};
use anyhow::{anyhow, ensure, Context, Result};
use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

pub(super) const STATE_FILES: [&str; 4] = ["runtime-meta", "base-drops", "base-drops_alt", "drops"];

pub(crate) fn is_drops_disabled(meta: &WorldMeta, opts: &PublishOptions) -> bool {
    if opts.disabled_modules.contains(DROPS_ID) {
        return true;
    }
    meta.records.get("modules.disabled").is_some_and(|raw| {
        raw.split(|c: char| c.is_ascii_whitespace() || c == ',')
            .any(|id| id == DROPS_ID)
    })
}

fn parse_item_names(raw: &str) -> Result<Vec<String>> {
    let names: Vec<String> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    let mut seen = BTreeSet::new();
    for name in &names {
        ensure!(seen.insert(name.as_str()), "duplicate item name {name}");
    }
    Ok(names)
}

fn modified_time(path: &Path) -> Result<Option<SystemTime>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    Ok(Some(fs::metadata(path)?.modified()?))
}

fn load_legacy_drops(bytes: &[u8]) -> Result<DropsSnapshot> {
    let mut sys = mw_mod_drops::DropsSystem::empty();
    sys.load_legacy(bytes).map_err(|e| anyhow!(e))?;
    Ok(mw_runtime::System::snapshot(&sys))
}

fn load_runtime_drops(store: &mut DirStore) -> Result<DropsSnapshot> {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut world = set
        .build(WorldConfig::default())
        .map_err(|e| anyhow!("drops module {e:?}"))?;
    world
        .load(store)
        .map_err(|e| anyhow!("invalid saved drops {e:?}"))?;
    Ok(world
        .snapshot::<DropsSnapshot>()
        .context("missing drops")?
        .1
        .clone())
}

fn state_gen(name: &str) -> Option<u64> {
    let rest = name.strip_prefix("state.")?.strip_suffix(".mws")?;
    rest.rsplit_once('.')?.1.parse().ok()
}

fn read_drops_from_store(
    store: &mut DirStore,
    meta: &WorldMeta,
    opts: &PublishOptions,
    has_runtime: bool,
    has_active_slot: bool,
    legacy_newer: bool,
) -> Result<(DropsSnapshot, Vec<String>)> {
    let mut item_names = match meta.records.get("items.names") {
        Some(raw) => parse_item_names(raw)?,
        None => Vec::new(),
    };
    if is_drops_disabled(meta, opts) {
        return Ok((DropsSnapshot::default(), item_names));
    }
    if has_runtime {
        let mut bare = ModuleSet::new()
            .build(WorldConfig::default())
            .map_err(|e| anyhow!("bare runtime {e:?}"))?;
        let report = bare
            .load(store)
            .map_err(|e| anyhow!("invalid runtime metadata {e:?}"))?;
        if item_names.is_empty() {
            if let Some(names) = bare.persisted_names("item") {
                item_names = names.to_vec();
            }
        }
        let runtime_declares_drops = report.kept_domains.iter().any(|d| d == DROPS_ID);
        if runtime_declares_drops {
            if legacy_newer {
                let bytes = store.read_state("drops")?.context("missing legacy drops")?;
                return Ok((load_legacy_drops(&bytes)?, item_names));
            }
            return Ok((load_runtime_drops(store)?, item_names));
        }
        if let Some(bytes) = store.read_state("drops")? {
            return Ok((load_legacy_drops(&bytes)?, item_names));
        }
        return Ok((DropsSnapshot::default(), item_names));
    }
    if let Some(bytes) = store.read_state("drops")? {
        return Ok((load_legacy_drops(&bytes)?, item_names));
    }
    ensure!(!has_active_slot, "missing runtime metadata");
    Ok((DropsSnapshot::default(), item_names))
}

pub(super) fn read_drops_and_items_gen(
    store: &mut DirStore,
    meta: &WorldMeta,
    opts: &PublishOptions,
) -> Result<(DropsSnapshot, Vec<String>)> {
    let rt_name = store.domain_file_name("runtime-meta");
    let drops_name = store.domain_file_name("drops");
    let has_runtime = rt_name.is_some();
    let has_active_slot = store.domain_file_name("base-drops").is_some()
        || store.domain_file_name("base-drops_alt").is_some();
    // 代文件布局下只按清单引用的代号判定，绝不比较 mtime：
    // 同代并存（`dg == rg`）只会在从旧布局导入首代或同一批次同时提交 `drops` 与
    // `runtime-meta` 时出现（例如旧档同时含两域文件被打包进同一代清单）。此时以清单里
    // 的运行时域 `runtime-meta` / `base-drops` 为准；仅当 `drops` 代号严格大于
    // `runtime-meta`（`dg > rg`）时才视为更晚的独立旧域写入。
    let legacy_newer = match (drops_name.as_deref(), rt_name.as_deref()) {
        (Some(d), Some(r)) => match (state_gen(d), state_gen(r)) {
            (Some(dg), Some(rg)) => dg > rg,
            _ => false,
        },
        _ => false,
    };
    read_drops_from_store(
        store,
        meta,
        opts,
        has_runtime,
        has_active_slot,
        legacy_newer,
    )
}

pub(super) fn read_drops_and_items(
    temp_dir: &Path,
    meta: &WorldMeta,
    opts: &PublishOptions,
) -> Result<(DropsSnapshot, Vec<String>)> {
    let meta_dir = temp_dir.join("_meta");
    let mut store = DirStore::create_legacy(&meta_dir, &Registry::new(), WorldMeta::default())?;
    for name in STATE_FILES {
        let _ = copy_if_exists(temp_dir, &meta_dir, &format!("state.{name}.mws"))?;
    }
    let has_runtime = meta_dir.join("state.runtime-meta.mws").try_exists()?;
    let has_active_slot = meta_dir.join("state.base-drops.mws").try_exists()?
        || meta_dir.join("state.base-drops_alt.mws").try_exists()?;
    let legacy_mtime = modified_time(&meta_dir.join("state.drops.mws"))?;
    let rt_mtime = modified_time(&meta_dir.join("state.runtime-meta.mws"))?;
    let legacy_newer = matches!((legacy_mtime, rt_mtime), (Some(l), Some(r)) if l > r);
    read_drops_from_store(
        &mut store,
        meta,
        opts,
        has_runtime,
        has_active_slot,
        legacy_newer,
    )
}
