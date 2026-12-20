//! 面向宿主打开存档流程的只读升级预判与目录级升级入口。

use crate::{
    codec, migrate, plan::JOURNAL, plan::META, probe, registry::normalize_domain, DirFs, FileKind,
    Options, Refusal, Registry, Report, SaveFs, Scope, Targets,
};
use mw_save::generation::{GenStore, SaveIo, MAX_MANIFEST_VERSION};
use mw_save::{SaveError, WorldMeta};
use std::path::Path;

struct ReadOnlyFsIo<'a>(&'a dyn SaveFs);

impl SaveIo for ReadOnlyFsIo<'_> {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        Ok(self
            .0
            .list()?
            .into_iter()
            .filter(|n| !n.contains('/'))
            .collect())
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        self.0.read(name)
    }
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        self.0.len(name)
    }
    fn write_file(&mut self, _: &str, _: &[u8]) -> Result<(), SaveError> {
        Err(SaveError::Corrupt("只读探测禁止写入".into()))
    }
    fn fsync_file(&mut self, _: &str) -> Result<(), SaveError> {
        Ok(())
    }
    fn rename(&mut self, _: &str, _: &str) -> Result<(), SaveError> {
        Err(SaveError::Corrupt("只读探测禁止改名".into()))
    }
    fn remove(&mut self, _: &str) -> Result<(), SaveError> {
        Err(SaveError::Corrupt("只读探测禁止删除".into()))
    }
    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        Ok(())
    }
}

fn check_generational(fs: &dyn SaveFs, targets: &Targets) -> Result<bool, Refusal> {
    let store = GenStore::open(ReadOnlyFsIo(fs)).map_err(|e| match e {
        SaveError::Version(found) => Refusal::TooNew {
            name: "save.manifest".into(),
            found,
            supported: MAX_MANIFEST_VERSION,
        },
        other => Refusal::MetaCorrupt(format!("manifest invalid: {other}")),
    })?;
    let meta_name = store
        .manifest()
        .map(|m| m.meta.name.clone())
        .unwrap_or_else(|| META.into());
    let bytes = store
        .read_meta()
        .map_err(|e| Refusal::MetaCorrupt(format!("meta read failed: {e}")))?
        .ok_or_else(|| Refusal::MetaCorrupt("missing metadata".into()))?;
    if let Some(found) = codec::version(&Scope::Meta, &bytes) {
        if found > targets.meta {
            return Err(Refusal::TooNew {
                name: meta_name,
                found,
                supported: targets.meta,
            });
        }
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| Refusal::MetaCorrupt("metadata is not utf-8".into()))?;
    WorldMeta::from_text(&text).map_err(|e| match e {
        SaveError::Version(found) => Refusal::TooNew {
            name: meta_name,
            found,
            supported: targets.meta,
        },
        other => Refusal::MetaCorrupt(format!("invalid metadata: {other}")),
    })?;
    Ok(false)
}

fn target_version(targets: &Targets, scope: &Scope) -> Option<u32> {
    match scope {
        Scope::Meta => Some(targets.meta),
        Scope::Region => Some(targets.region),
        Scope::State(id) => targets.states.get(id).copied().or_else(|| {
            let key = normalize_domain(id);
            targets
                .states
                .iter()
                .find(|(k, _)| normalize_domain(k) == key)
                .map(|(_, &v)| v)
        }),
    }
}

/// 只读检查存档是否需要恢复或升级，不要求传入迁移注册表，也不会写入任何文件。
///
/// 返回 `Ok(true)` 表示存在待恢复的迁移日志、低于目标版本的文件或待隔离的损坏文件；
/// 返回 `Ok(false)` 表示存档已处于目标版本且无需处理；
/// 若元数据缺失、损坏，或存在高于目标版本的文件，返回对应的 [`Refusal`]。
pub fn needs_upgrade(fs: &dyn SaveFs, targets: &Targets) -> Result<bool, Refusal> {
    let names = fs
        .list()
        .map_err(|err| Refusal::MetaCorrupt(format!("list failed: {err}")))?;
    if names.iter().any(|n| n == JOURNAL) {
        return Ok(true);
    }
    if names.iter().any(|n| n == META) {
        let bytes = fs
            .read(META)
            .map_err(|err| Refusal::MetaCorrupt(format!("read failed: {err}")))?;
        if mw_save::is_generational_stub(&String::from_utf8_lossy(&bytes)) {
            return check_generational(fs, targets);
        }
    }
    let view =
        probe(fs, targets).map_err(|err| Refusal::MetaCorrupt(format!("probe failed: {err:?}")))?;
    if view.files.iter().any(|f| f.kind == FileKind::Journal) {
        return Ok(true);
    }
    let meta = view
        .files
        .iter()
        .find(|f| f.kind == FileKind::Meta)
        .ok_or_else(|| Refusal::MetaCorrupt("missing metadata".into()))?;
    let mut needs = false;
    for f in &view.files {
        let Some(scope) = f.kind.scope() else {
            continue;
        };
        if scope != Scope::Meta && !f.checksum_ok {
            needs = true;
            continue;
        }
        if let (Some(found), Some(supported)) = (f.version, target_version(targets, &scope)) {
            if found > supported {
                return Err(Refusal::TooNew {
                    name: f.name.clone(),
                    found,
                    supported,
                });
            }
            if found < supported {
                needs = true;
            }
        }
    }
    if !meta.checksum_ok {
        return Err(Refusal::MetaCorrupt("invalid metadata".into()));
    }
    if meta.version.is_none() {
        return Err(Refusal::MetaCorrupt("missing version".into()));
    }
    Ok(needs)
}

/// 对已关闭且由调用方独占持有的存档目录执行迁移事务。
///
/// 若 `dir` 不存在或不是目录，返回对应的 [`std::io::Error`]；
/// 否则构造 [`DirFs`] 并委托 [`migrate`] 完成日志恢复、备份、迁移与失败回滚。
pub fn upgrade_dir(
    dir: &Path,
    registry: &Registry,
    targets: &Targets,
    options: &Options,
) -> Result<Report, std::io::Error> {
    let meta = std::fs::metadata(dir)?;
    if !meta.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "save path is not a directory",
        ));
    }
    let mut fs = DirFs::new(dir);
    Ok(migrate(&mut fs, registry, targets, options))
}
