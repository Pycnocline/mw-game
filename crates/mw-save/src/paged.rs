//! 分页状态域：一个大域拆成“目录 + 若干页”，改一页只重写那一页和目录（#1239）。
//!
//! 目录写在原域名下，页写在保留前缀 `pg--` 的域里，两者都是普通状态域，由存储按代提交。
//! 本模块不认识页里的内容：页键与页修订由持有者给出。内容一变就要换新值：用单调计数
//! （读档时从 [`PagedDomain::pages`] 里接着数）或页内容的摘要。
//!
//! 一页能否跳过编码，要同时满足：持有者修订与本进程上次写出（或读入）的记录相同，
//! 且存储里的目录项与该记录一致。写盘失败、批次放弃或回退到旧代时目录对不上，自动重写，
//! 所以不需要额外的落盘确认。
//!
//! 一次 [`write_paged`] 的全部写入必须落在同一代，调用方用
//! [`StateStore::begin_group`] 与 [`StateStore::end_group`] 包住。

use crate::bytes::{Reader, Writer};
use crate::error::SaveError;
use crate::region::checksum;
use crate::state::StateStore;
use std::collections::BTreeMap;

/// 按域名取一份状态字节的回调。
pub type ReadDomain<'a> = dyn FnMut(&str) -> Result<Option<Vec<u8>>, SaveError> + 'a;

/// 页域名前缀。普通域名不得以它开头。
pub const PAGE_PREFIX: &str = "pg--";
/// 单页字节上限。超过时拒绝保存，原档不动。
pub const MAX_PAGE_BYTES: usize = 4 << 20;
/// 单个域的页数上限。
pub const MAX_PAGES: usize = 1 << 16;

const DIR_MAGIC: &[u8; 4] = b"MWPD";
const PAGE_MAGIC: &[u8; 4] = b"MWPG";
const FORMAT: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    rev: u64,
    len: u64,
    sum: u32,
}

/// 本进程对某个分页域最后一次写出或读入的页记录。
#[derive(Clone, Debug, Default)]
pub struct PageLedger(BTreeMap<u64, Entry>);

/// 读出的分页域。
#[derive(Debug)]
pub struct PagedDomain {
    /// 持有者的根数据。
    pub root: Vec<u8>,
    /// `(页键, 页修订, 页内容)`，按页键升序。
    pub pages: Vec<(u64, u64, Vec<u8>)>,
    /// 与读入内容对应的记录，交给下一次 [`write_paged`]。
    pub ledger: PageLedger,
}

fn corrupt(what: impl std::fmt::Display) -> SaveError {
    SaveError::Corrupt(format!("分页域：{what}"))
}

fn page_name(domain: &str, key: u64) -> String {
    format!("{PAGE_PREFIX}{domain}--{key:016x}")
}

/// 这段字节是不是分页目录。
pub fn is_page_directory(bytes: &[u8]) -> bool {
    bytes.starts_with(DIR_MAGIC)
}

struct Directory {
    root: Vec<u8>,
    entries: BTreeMap<u64, Entry>,
}

fn decode_directory(bytes: &[u8]) -> Result<Directory, SaveError> {
    let body = bytes
        .strip_prefix(DIR_MAGIC)
        .ok_or_else(|| corrupt("目录头不对"))?;
    let mut r = Reader::new(body);
    let format = r.u32().map_err(corrupt)?;
    if format > FORMAT {
        return Err(SaveError::Version(format));
    }
    let root = r.bytes().map_err(corrupt)?.to_vec();
    let count = r.u32().map_err(corrupt)? as usize;
    if count > MAX_PAGES {
        return Err(corrupt("页数超限"));
    }
    let mut entries = BTreeMap::new();
    for _ in 0..count {
        let key = r.u64().map_err(corrupt)?;
        let entry = Entry {
            rev: r.u64().map_err(corrupt)?,
            len: r.u64().map_err(corrupt)?,
            sum: r.u32().map_err(corrupt)?,
        };
        if entries.insert(key, entry).is_some() {
            return Err(corrupt("页键重复"));
        }
    }
    if !r.is_empty() {
        return Err(corrupt("目录末尾有多余字节"));
    }
    Ok(Directory { root, entries })
}

/// 页自带所属域、页键与修订，放错位置能认出来。
fn encode_page(domain: &str, key: u64, rev: u64, payload: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.str(domain).u64(key).u64(rev).bytes(payload);
    let mut out = PAGE_MAGIC.to_vec();
    out.extend(w.finish());
    out
}

fn decode_page(domain: &str, key: u64, rev: u64, bytes: &[u8]) -> Result<Vec<u8>, SaveError> {
    let body = bytes
        .strip_prefix(PAGE_MAGIC)
        .ok_or_else(|| corrupt("页头不对"))?;
    let mut r = Reader::new(body);
    let owner = r.str().map_err(corrupt)?;
    let (k, v) = (r.u64().map_err(corrupt)?, r.u64().map_err(corrupt)?);
    if (owner, k, v) != (domain, key, rev) {
        return Err(corrupt(format!("{domain} 第 {key} 页归属或修订不符")));
    }
    let payload = r.bytes().map_err(corrupt)?.to_vec();
    if !r.is_empty() {
        return Err(corrupt("页末尾有多余字节"));
    }
    Ok(payload)
}

/// 一次 [`write_paged`] 的结果。
#[derive(Debug)]
pub struct PagedWrite {
    /// 实际编码并写出的页数。
    pub encoded: usize,
    /// 写到原域名下的目录字节，供调用方另行记校验。
    pub directory: Vec<u8>,
}

/// 写一个分页域。`pages` 是当前全部在用页的 `(页键, 修订)`，不在其中的旧页会删掉；
/// `encode` 只为需要重写的页调用。
pub fn write_paged(
    store: &mut dyn StateStore,
    domain: &str,
    root: &[u8],
    pages: &[(u64, u64)],
    ledger: &mut PageLedger,
    encode: &mut dyn FnMut(u64) -> Vec<u8>,
) -> Result<PagedWrite, SaveError> {
    if domain.starts_with(PAGE_PREFIX) {
        return Err(corrupt(format!("域名 {domain} 占用了页前缀")));
    }
    if pages.len() > MAX_PAGES {
        return Err(corrupt(format!("{domain} 页数超限")));
    }
    // 读不懂的旧目录按“没有旧页”处理：全部重写，多出的旧页留在存档里不被引用。
    let old = store
        .read_state(domain)?
        .filter(|b| is_page_directory(b))
        .and_then(|b| decode_directory(&b).ok())
        .map(|d| d.entries)
        .unwrap_or_default();
    let mut next = BTreeMap::new();
    let mut fresh = Vec::new();
    for &(key, rev) in pages {
        let known = ledger.0.get(&key).filter(|e| e.rev == rev);
        let entry = match known.filter(|e| old.get(&key) == Some(*e)) {
            Some(e) => *e,
            None => {
                let bytes = encode_page(domain, key, rev, &encode(key));
                if bytes.len() > MAX_PAGE_BYTES {
                    return Err(corrupt(format!("{domain} 第 {key} 页超过单页上限")));
                }
                let entry = Entry {
                    rev,
                    len: bytes.len() as u64,
                    sum: checksum(&bytes),
                };
                fresh.push((key, bytes));
                entry
            }
        };
        if next.insert(key, entry).is_some() {
            return Err(corrupt(format!("{domain} 页键 {key} 重复")));
        }
    }
    // 全部页编码并通过上限检查后才动存储，超限时原档保持原样。
    let encoded = fresh.len();
    for (key, bytes) in fresh {
        store.write_state(&page_name(domain, key), &bytes)?;
    }
    for key in old.keys().filter(|k| !next.contains_key(k)) {
        store.remove_state(&page_name(domain, *key))?;
    }
    let mut w = Writer::new();
    w.u32(FORMAT).bytes(root).u32(next.len() as u32);
    for (key, e) in &next {
        w.u64(*key).u64(e.rev).u64(e.len).u32(e.sum);
    }
    let mut dir = DIR_MAGIC.to_vec();
    dir.extend(w.finish());
    store.write_state(domain, &dir)?;
    ledger.0 = next;
    Ok(PagedWrite {
        encoded,
        directory: dir,
    })
}

/// 按目录读回全部页，并逐页核对长度、校验、归属与修订。任何一页不对整个域报错。
/// `directory` 是原域名下读出的字节。
pub fn read_paged(
    store: &mut dyn StateStore,
    domain: &str,
    directory: &[u8],
) -> Result<PagedDomain, SaveError> {
    read_paged_with(&mut |name| store.read_state(name), domain, directory)
}

/// 同 [`read_paged`]，由调用方给读域的办法（只读视图等）。
pub fn read_paged_with(
    read: &mut ReadDomain<'_>,
    domain: &str,
    directory: &[u8],
) -> Result<PagedDomain, SaveError> {
    let dir = decode_directory(directory)?;
    let mut pages = Vec::with_capacity(dir.entries.len());
    for (&key, e) in &dir.entries {
        let bytes = read(&page_name(domain, key))?
            .ok_or_else(|| corrupt(format!("{domain} 缺第 {key} 页")))?;
        if bytes.len() as u64 != e.len || checksum(&bytes) != e.sum {
            return Err(corrupt(format!("{domain} 第 {key} 页长度或校验不符")));
        }
        pages.push((key, e.rev, decode_page(domain, key, e.rev, &bytes)?));
    }
    Ok(PagedDomain {
        root: dir.root,
        pages,
        ledger: PageLedger(dir.entries),
    })
}
