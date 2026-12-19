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

fn is_drops_disabled(meta: &WorldMeta, opts: &PublishOptions) -> bool {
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

pub(super) fn read_drops_and_items(
    temp_dir: &Path,
    meta: &WorldMeta,
    opts: &PublishOptions,
) -> Result<(DropsSnapshot, Vec<String>)> {
    let meta_dir = temp_dir.join("_meta");
    let mut store = DirStore::create(&meta_dir, &Registry::new(), WorldMeta::default())?;
    for name in STATE_FILES {
        let _ = copy_if_exists(temp_dir, &meta_dir, &format!("state.{name}.mws"))?;
    }
    let has_runtime = meta_dir.join("state.runtime-meta.mws").try_exists()?;
    let has_active_slot = meta_dir.join("state.base-drops.mws").try_exists()?
        || meta_dir.join("state.base-drops_alt.mws").try_exists()?;
    let legacy_mtime = modified_time(&meta_dir.join("state.drops.mws"))?;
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
            .load(&mut store)
            .map_err(|e| anyhow!("invalid runtime metadata {e:?}"))?;
        if item_names.is_empty() {
            if let Some(names) = bare.persisted_names("item") {
                item_names = names.to_vec();
            }
        }
        let runtime_declares_drops = report.kept_domains.iter().any(|d| d == DROPS_ID);
        if runtime_declares_drops {
            let rt_mtime = modified_time(&meta_dir.join("state.runtime-meta.mws"))?;
            let legacy_newer = matches!((legacy_mtime, rt_mtime), (Some(l), Some(r)) if l > r);
            if legacy_newer {
                let bytes = store.read_state("drops")?.context("missing legacy drops")?;
                return Ok((load_legacy_drops(&bytes)?, item_names));
            }
            return Ok((load_runtime_drops(&mut store)?, item_names));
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
