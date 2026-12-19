//! 旧布局（`world.txt` 版本 1 加 `r.x.y.z.mwr`、`state.<域>.mws`）导入成代文件布局第 1 代。
//!
//! 顺序保证崩溃安全：先提交第 1 代清单（旧文件原样不动），再把 `world.txt` 换成桩，最后才删旧文件。
//! 任何一步之后中断，重跑都会接着完成；桩换上之前旧布局始终可读。调用方须独占存档目录（持有存档锁），
//! 备份由 `mw-migrate` 在调用前做。

use super::{DirIo, GenStore, SaveIo};
use crate::error::SaveError;
use crate::gens::{is_stub, STUB};
use crate::meta::WorldMeta;
use crate::region;
use std::fs;
use std::path::Path;

/// 一次导入的结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct LegacyImport {
    /// 目录本来就是代文件布局，只做了收尾。
    pub already: bool,
    /// 导入后的代号。
    pub generation: u64,
    /// 导入的区域文件数。
    pub regions: usize,
    /// 导入的状态域数。
    pub domains: usize,
    /// 损坏而没有导入的文件（原样保留在目录里）。
    pub skipped: Vec<String>,
    /// 收尾时删掉的旧文件数。
    pub removed: usize,
}

fn legacy_region(name: &str) -> Option<[i32; 3]> {
    let parts: Vec<&str> = name
        .strip_prefix("r.")?
        .strip_suffix(".mwr")?
        .split('.')
        .collect();
    let v: Vec<i32> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    (parts.len() == 3 && v.len() == 3 && region::file_name([v[0], v[1], v[2]]) == name)
        .then(|| [v[0], v[1], v[2]])
}

fn legacy_domain(name: &str) -> Option<&str> {
    let d = name.strip_prefix("state.")?.strip_suffix(".mws")?;
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
    (!d.is_empty() && d.bytes().all(ok)).then_some(d)
}

/// 把 `dir` 里的旧布局存档导入成第 1 代并换上桩。已经是代文件布局时只清理旧文件。
pub fn import_legacy(dir: &Path) -> Result<LegacyImport, SaveError> {
    let mut io = DirIo::new(dir)?;
    let world = fs::read_to_string(dir.join("world.txt"))?;
    let mut out = LegacyImport {
        already: is_stub(&world),
        ..LegacyImport::default()
    };
    let names = io.list()?;
    let mut regions = Vec::new();
    let mut domains = Vec::new();
    for name in &names {
        if let Some(r) = legacy_region(name) {
            match fs::read(dir.join(name))
                .map_err(SaveError::from)
                .and_then(|b| {
                    region::decode(&b)?;
                    Ok(b)
                }) {
                Ok(bytes) => regions.push((name.clone(), r, bytes)),
                Err(e) => out.skipped.push(format!("{name}：{e}")),
            }
        } else if let Some(d) = legacy_domain(name) {
            match fs::read(dir.join(name))
                .map_err(SaveError::from)
                .and_then(|b| crate::state::decode(&b))
            {
                Ok(bytes) => domains.push((name.clone(), d.to_string(), bytes)),
                Err(e) => out.skipped.push(format!("{name}：{e}")),
            }
        }
    }
    if !out.already {
        WorldMeta::from_text(&world)?;
        let mut store = GenStore::open(DirIo::new(dir)?)?;
        let mut tx = store.begin_commit();
        tx.set_meta(world.into_bytes());
        for (_, r, bytes) in &regions {
            tx.put_region(*r, bytes.clone());
        }
        for (_, d, bytes) in &domains {
            tx.put_domain(d, bytes.clone());
        }
        out.generation = tx.commit(0)?;
        crate::backup::write_atomic(&dir.join("world.txt"), STUB.as_bytes())?;
        io.fsync_dir()?;
    } else {
        out.generation = GenStore::open(DirIo::new(dir)?)?.generation();
    }
    out.regions = regions.len();
    out.domains = domains.len();
    // 只删确认已导入（或已在清单里）的旧文件，损坏的留着。
    let done = regions
        .iter()
        .map(|r| &r.0)
        .chain(domains.iter().map(|d| &d.0));
    for name in done {
        io.remove(name)?;
        out.removed += 1;
    }
    io.fsync_dir()?;
    Ok(out)
}
