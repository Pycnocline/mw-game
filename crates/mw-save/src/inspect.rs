//! 存档体检：各部分占多少、最近一次保存重写了多少、其中真正变了多少。全程只读。
//!
//! 只认代文件布局。磁盘上留着最近两代，两份清单一比就知道最近一次保存写了哪些文件。

use crate::error::SaveError;
use crate::generation::{DirIo, FileRef, GenStore, Manifest};
use crate::paged::PAGE_PREFIX;
use std::collections::BTreeMap;
use std::path::Path;

/// 比较内容时的块大小，和常见磁盘的最小写入单位相同。
pub const BLOCK: usize = 4096;

/// 存档里的一部分：一个维度的地形，或一个状态域（分页的域连同它的全部页）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// 文件数。
    pub files: usize,
    /// 总字节。
    pub bytes: u64,
    /// 最近一次保存重写的文件数。
    pub written_files: usize,
    /// 最近一次保存重写的字节。
    pub written: u64,
    /// 重写的字节里，和上一代同位置内容不同的 4 KiB 块合计。
    /// 中间插入或删除会让后面的内容整体错位，那时它偏大。
    pub changed: u64,
}

/// 一份存档的体检结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// 当前代号。
    pub generation: u64,
    /// 用来对照的上一代；已经不在磁盘上时为 `None`，此时各部分的重写量都是 0。
    pub previous: Option<u64>,
    /// 清单文件自己的字节。每次保存都整份重写，不计入 `parts`。
    pub manifest_bytes: u64,
    /// 各部分，键是显示名。
    pub parts: BTreeMap<String, Part>,
}

impl Report {
    /// 全部部分合计，不含清单。
    pub fn total(&self) -> Part {
        self.parts.values().fold(Part::default(), |a, b| Part {
            files: a.files + b.files,
            bytes: a.bytes + b.bytes,
            written_files: a.written_files + b.written_files,
            written: a.written + b.written,
            changed: a.changed + b.changed,
        })
    }
}

/// 分页域的目录和页归到同一个名字下。
fn owner(domain: &str) -> &str {
    domain
        .strip_prefix(PAGE_PREFIX)
        .and_then(|rest| rest.rsplit_once("--"))
        .map_or(domain, |(name, _)| name)
}

/// 清单里的每个文件：`(所属部分, 上一代里找同一份内容用的键, 文件)`。
fn entries(m: &Manifest) -> Vec<(String, String, &FileRef)> {
    let mut out = vec![("世界信息".to_owned(), "meta".to_owned(), &m.meta)];
    for (pos, f) in &m.regions {
        out.push(("地形".into(), format!("region {pos:?}"), f));
    }
    for (pos, deltas) in &m.region_deltas {
        for f in deltas {
            out.push(("地形".into(), format!("region_delta {pos:?} {}", f.name), f));
        }
    }
    for (name, f) in &m.domains {
        out.push((owner(name).into(), format!("domain {name}"), f));
    }
    for ((dim, pos), f) in &m.dim_regions {
        out.push((format!("{dim}/地形"), format!("region {dim} {pos:?}"), f));
    }
    for ((dim, pos), deltas) in &m.dim_region_deltas {
        for f in deltas {
            out.push((
                format!("{dim}/地形"),
                format!("region_delta {dim} {pos:?} {}", f.name),
                f,
            ));
        }
    }
    for ((dim, name), f) in &m.dim_domains {
        let part = format!("{dim}/{}", owner(name));
        out.push((part, format!("domain {dim} {name}"), f));
    }
    out
}

fn changed_bytes(new: &[u8], old: &[u8]) -> u64 {
    let mut old = old.chunks(BLOCK);
    new.chunks(BLOCK)
        .filter(|block| old.next() != Some(*block))
        .map(|block| block.len() as u64)
        .sum()
}

fn manifest_file(dir: &Path, gen: u64) -> std::path::PathBuf {
    dir.join(format!("save.{gen}.manifest"))
}

/// 体检一份存档。不加锁也不清理，游戏开着时可能正好碰上换代而报错，重跑即可。
pub fn inspect(dir: &Path) -> Result<Report, SaveError> {
    let store = GenStore::open(DirIo::open_readonly(dir)?)?;
    let now = store
        .manifest()
        .ok_or_else(|| SaveError::Corrupt("不是代文件布局的存档，或没有完整的一代".into()))?;
    let before = match now.prev {
        Some(gen) => match std::fs::read_to_string(manifest_file(dir, gen)) {
            Ok(text) => Some(Manifest::from_text(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        },
        None => None,
    };
    let old: Option<BTreeMap<String, &FileRef>> = before
        .as_ref()
        .map(|m| entries(m).into_iter().map(|(_, k, f)| (k, f)).collect());
    let mut parts: BTreeMap<String, Part> = BTreeMap::new();
    for (name, key, file) in entries(now) {
        let part = parts.entry(name).or_default();
        part.files += 1;
        part.bytes += file.len;
        let Some(old) = &old else { continue };
        let old = old.get(&key);
        if old.is_some_and(|o| o.name == file.name) {
            continue;
        }
        part.written_files += 1;
        part.written += file.len;
        let new = std::fs::read(dir.join(&file.name))?;
        part.changed += match old {
            Some(o) => changed_bytes(&new, &std::fs::read(dir.join(&o.name))?),
            None => file.len,
        };
    }
    Ok(Report {
        generation: now.gen,
        previous: before.map(|m| m.gen),
        manifest_bytes: std::fs::metadata(manifest_file(dir, now.gen))?.len(),
        parts,
    })
}
