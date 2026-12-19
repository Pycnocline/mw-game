//! 面向宿主打开存档流程的只读升级预判与目录级升级入口。

use crate::{
    migrate, probe, registry::normalize_domain, DirFs, FileKind, Options, Refusal, Registry,
    Report, SaveFs, Scope, Targets,
};
use std::path::Path;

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
