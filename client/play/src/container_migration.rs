//! 在宿主持有 SaveLock 期间预检两个域。旧布局共用迁移日志，代文件只提交一次。
use crate::chests::Chests;
use crate::container_legacy::Legacy;
use crate::furnaces::Furnaces;
use crate::saving::Saving;
use crate::saving_meta::{migrate_report_notices, migrate_stamp, SaveNotice};
use crate::{chests_save as chest, furnaces_save as furnace};
use mw_migrate::{
    Context, CorruptPolicy, MigrateError, Migration, Options, Outcome, Payload, Scope,
};
use mw_save::{backup, ChunkStore, DirStore, StateStore};
use mw_world::BlockRegistry;
use std::path::Path;

// 只对本次已完整解码的输入应用预先编码的结果。步骤间也核对输入，避免重读时发生变化。
struct Step {
    name: &'static str,
    before: Vec<u8>,
    after: Vec<u8>,
}
impl Migration for Step {
    fn scope(&self) -> Scope {
        Scope::State(self.name.into())
    }
    fn from(&self) -> u32 {
        self.before[0].into()
    }
    fn apply(&self, input: Payload, _: &Context) -> Result<Payload, MigrateError> {
        match input {
            Payload::State(b) if b == self.before => Ok(Payload::State(self.after.clone())),
            _ => Err(MigrateError::BadOutput),
        }
    }
}

pub(crate) fn read(store: &DirStore, dir: &Path, key: &str) -> Result<Option<Vec<u8>>, String> {
    let data = store
        .read_state_checked(key)
        .map_err(|e| format!("{key}：{e}"))?;
    if data.is_none() {
        // 布局导入可能跳过损坏域并留下旧文件；不能把这种缺席当成新世界。
        if store.is_generational()
            && dir
                .join(format!("state.{key}.mws"))
                .try_exists()
                .map_err(|e| e.to_string())?
        {
            return Err(format!("{key} 未导入代文件，仍有旧域文件，请恢复存档备份"));
        }
        let prefix = format!("state.{key}.");
        if backup::scan_corrupt(dir)
            .map_err(|e| e.to_string())?
            .iter()
            .any(|n| n.starts_with(&prefix))
        {
            return Err(format!("{key} 仅剩隔离文件，请恢复存档备份"));
        }
    }
    match data {
        Some(bytes) if mw_save::paged::is_page_directory(&bytes) => {
            mw_save::paged_entries::join_records(key, &bytes, &mut |page| {
                store.read_state_checked(page)
            })
            .map(|(whole, _)| Some(whole))
            .map_err(|e| format!("{key}：{e}"))
        }
        data => Ok(data),
    }
}

fn prepare(
    store: &DirStore,
    dir: &Path,
    c: &mut Chests,
    locks: &mut mw_mod_containers::Locks,
    f: &mut Furnaces,
) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    if let Some(bytes) = read(store, dir, mw_mod_containers::LOCKS_STATE)? {
        *locks = mw_mod_containers::Locks::decode(&bytes)?;
    }
    if let Some(mut b) = read(store, dir, "chests")? {
        if b.first() == Some(&1) {
            let v2 = chest::v1_to_v2(&b).map_err(|e| format!("chests v1：{e}"))?;
            steps.push(Step {
                name: "chests",
                before: b,
                after: v2.clone(),
            });
            b = v2;
        }
        // 使用存盘原表，避免混入本次装配新补的门或工厂方块。
        let original = if b.first() == Some(&2) {
            Some(mw_save::read_world_meta(dir).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let mut old = Legacy::new(original.as_ref().unwrap_or(store.meta()));
        chest::decode(&b, c, &mut old).map_err(|e| format!("chests：{e}"))?;
        if b[0] != chest::VERSION {
            // 迁移框架逐版本推进：中间版本只改版本字节，最后一步落到现行编码。
            let last = chest::encode(c)?;
            let mut before = b.clone();
            for v in b[0]..chest::VERSION {
                let mut after = last.clone();
                after[0] = v + 1;
                steps.push(Step {
                    name: "chests",
                    before: std::mem::replace(&mut before, after.clone()),
                    after,
                });
            }
        }
    }
    if let Some(b) = read(store, dir, "furnaces")? {
        furnace::decode(&b, f, &c.items).map_err(|e| format!("furnaces：{e}"))?;
        if b[0] != furnace::VERSION {
            steps.push(Step {
                name: "furnaces",
                before: b,
                after: furnace::encode(f, &c.items)?,
            });
        }
    }
    validate_positions(c, f)?;
    Ok(steps)
}

pub(crate) fn validate_positions(c: &Chests, f: &Furnaces) -> Result<(), String> {
    if let Some(pos) = c.entries().keys().find(|p| f.entries().contains_key(*p)) {
        return Err(format!("箱子与熔炉位置重复：{pos:?}"));
    }
    Ok(())
}

fn plan(steps: Vec<Step>) -> Result<(mw_migrate::Registry, mw_migrate::Targets, Options), String> {
    let mut targets = mw_migrate::current_targets();
    let mut options = Options {
        stamp: migrate_stamp(),
        ..Default::default()
    };
    // 两域已预检。没有容器迁移时，沿用宿主对其他坏域的隔离策略。
    if steps.is_empty() {
        return Ok((mw_migrate::builtin(), targets, options));
    }
    options.corrupt = CorruptPolicy::Abort;
    let mut reg = mw_migrate::builtin();
    for step in steps {
        reg.add(Box::new(step)).map_err(|e| format!("{e:?}"))?;
    }
    targets
        .states
        .insert("chests".into(), chest::VERSION.into());
    targets
        .states
        .insert("furnaces".into(), furnace::VERSION.into());
    Ok((reg, targets, options))
}

fn old_layout(dir: &Path, steps: Vec<Step>) -> Result<Vec<SaveNotice>, String> {
    if !steps.is_empty() {
        for name in ["chests", "furnaces"] {
            if dir.join(format!("state.{name}_alt.mws")).exists() {
                return Err(format!("{name} 存在双槽文件，请核对宿主与存档类型"));
            }
        }
    }
    let (reg, targets, options) = plan(steps)?;
    let fs = mw_migrate::DirFs::new(dir);
    if !mw_migrate::needs_upgrade(&fs, &targets).map_err(|e| format!("拒绝打开存档：{e:?}"))?
    {
        return Ok(vec![]);
    }
    let report =
        mw_migrate::upgrade_dir(dir, &reg, &targets, &options).map_err(|e| e.to_string())?;
    match report.outcome {
        Outcome::NoOp | Outcome::Migrated => Ok(migrate_report_notices(&report)),
        other => Err(format!(
            "容器升级未完成：{other:?}，备份 {:?}",
            report.backup
        )),
    }
}

fn commit(store: &mut DirStore, steps: &[Step]) -> Result<(), mw_save::SaveError> {
    store.begin_batch();
    for step in steps {
        if step.name == "chests" && step.after[0] != chest::VERSION {
            continue;
        }
        store.write_state(step.name, &step.after)?;
    }
    store.flush()
}

fn generations(
    store: &mut DirStore,
    dir: &Path,
    registry: &dyn BlockRegistry,
    steps: &[Step],
) -> Result<Vec<SaveNotice>, String> {
    if steps.is_empty() {
        return Ok(vec![]);
    }
    let previous = store.generation();
    let mut stamp = migrate_stamp();
    let backups = dir.join(backup::BACKUPS_DIR);
    while backups
        .join(format!("b.{stamp}"))
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        stamp = stamp.checked_add(1).ok_or("备份编号已用尽")?;
    }
    let name =
        backup::create_backup(dir, stamp, 3).map_err(|e| format!("容器升级备份失败：{e}"))?;
    let notices = vec![SaveNotice::Migrated(Some(name))];
    if commit(store, steps).is_ok() {
        return Ok(notices);
    }
    *store = DirStore::open_writable(dir, registry).map_err(|e| e.to_string())?;
    if store.generation() == previous {
        commit(store, steps).map_err(|e| format!("重交容器快照失败：{e}"))?;
    }
    for step in steps.iter().rev() {
        if step.name == "chests" && step.after[0] != chest::VERSION {
            continue;
        }
        if read(store, dir, step.name)?.as_ref() != Some(&step.after) {
            return Err(format!("{} 提交结果不明，请从升级前备份恢复", step.name));
        }
    }
    Ok(notices)
}

pub(crate) fn load(
    saving: &mut Saving,
    registry: &dyn BlockRegistry,
    c: &mut Chests,
    locks: &mut mw_mod_containers::Locks,
    f: &mut Furnaces,
) -> Result<(), String> {
    let notices = saving.with_store(|store| {
        let dir = &saving.dir;
        let steps = prepare(store, dir, c, locks, f)?;
        // 旧布局先完成两个域的版本迁移，随后按宿主约定转成代文件。
        // 两域都能读取后才允许清理孤儿、启动区域巡检和提交新版。
        if !store.is_generational() {
            let mut notices = old_layout(dir, steps)?;
            let layout = mw_migrate::upgrade_layout(dir, migrate_stamp(), 3)
                .map_err(|e| format!("存档布局升级失败：{e:?}"))?;
            if let Some(backup) = layout.backup {
                notices.push(SaveNotice::Migrated(Some(backup)));
            }
            *store = DirStore::open_writable(dir, registry).map_err(|e| e.to_string())?;
            return Ok(notices);
        }
        *store = DirStore::open_writable(dir, registry).map_err(|e| e.to_string())?;
        generations(store, dir, registry, &steps)
    })?;
    saving.pending.extend(notices);
    Ok(())
}

#[cfg(test)]
mod recovery;
