//! 按方块坐标分页的条目域：[`crate::encode_entries`] 形态的大域
//! 按三维空间桶分页写出，改一台设备只重写它所在的页（#1240）。
//!
//! 页修订取页内容的摘要，内容不变就不重写。编码仍由持有者对全部条目做一遍，
//! 省下的是写盘量。不按代提交的存储保持整域写法，读取两种写法都认。

use crate::bytes::{decode_entries, encode_entries};
use crate::error::SaveError;
use crate::paged::{is_page_directory, read_paged, read_paged_with, write_paged};
use crate::paged::{PageLedger, ReadDomain};
use crate::state::StateStore;
use mw_coord::Coord;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 一页覆盖的空间：水平各 32 格，竖直 8 格，最多 8192 个位置。
const PAGE_BITS: [u32; 3] = [5, 3, 5];

/// 位置所在的页键。页键只由坐标决定，增删设备不会让别的设备换页。
pub fn page_of(p: BlockPos) -> u64 {
    // 每轴取页坐标的低 21 位，负坐标按欧几里得除法落桶。相隔数千万格的两页会同键，
    // 只是并成一页写，读写都不出错。
    let part = |v: Coord, bits: u32| (v >> bits) as u64 & 0x1f_ffff;
    let (y, z) = (part(p.y, PAGE_BITS[1]), part(p.z, PAGE_BITS[2]));
    part(p.x, PAGE_BITS[0]) | (y << 21) | (z << 42)
}

fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// 写一个条目域。返回实际重写的页数；整域写法返回 0。
pub fn write_entries(
    store: &mut dyn StateStore,
    domain: &str,
    entries: Vec<(BlockPos, Vec<u8>)>,
    ledger: &mut PageLedger,
) -> Result<usize, SaveError> {
    if !store.immutable_generations() {
        store.write_state(domain, &encode_entries(&entries))?;
        return Ok(0);
    }
    let mut buckets: BTreeMap<u64, Vec<(BlockPos, Vec<u8>)>> = BTreeMap::new();
    for entry in entries {
        buckets.entry(page_of(entry.0)).or_default().push(entry);
    }
    let pages = buckets
        .into_iter()
        .map(|(key, list)| (key, encode_entries(&list)))
        .collect();
    write_buckets(store, domain, &[], pages, ledger)
}

fn write_buckets(
    store: &mut dyn StateStore,
    domain: &str,
    root: &[u8],
    mut pages: BTreeMap<u64, Vec<u8>>,
    ledger: &mut PageLedger,
) -> Result<usize, SaveError> {
    let revs: Vec<(u64, u64)> = pages.iter().map(|(k, b)| (*k, digest(b))).collect();
    let opened = store.begin_group();
    let written = write_paged(store, domain, root, &revs, ledger, &mut |key| {
        pages.remove(&key).expect("只为列出的页取一次内容")
    });
    let ended = store.end_group(opened, written.is_ok());
    let written = written?;
    ended?;
    Ok(written.encoded)
}

/// 读一个条目域，总是交回整域写法的字节。没存过返回 `None`。
pub fn read_entries(
    store: &mut dyn StateStore,
    domain: &str,
    ledger: &mut PageLedger,
) -> Result<Option<Vec<u8>>, SaveError> {
    let Some(bytes) = store.read_state(domain)? else {
        return Ok(None);
    };
    if !is_page_directory(&bytes) {
        return Ok(Some(bytes));
    }
    let saved = read_paged(store, domain, &bytes)?;
    let mut all = Vec::new();
    for (key, _, page) in &saved.pages {
        let entries = decode_entries(page).map_err(SaveError::Corrupt)?;
        if entries.iter().any(|(p, _)| page_of(*p) != *key) {
            return Err(SaveError::Corrupt(format!("{domain}：条目放错了页")));
        }
        all.extend(entries);
    }
    *ledger = saved.ledger;
    Ok(Some(encode_entries(&all)))
}

/// 整域形态：`版本 u8、记录数 u32 小端`，后接各记录。记录自带长度信息，
/// 且以方块坐标（[`mw_coord::put3`] 的格式）开头。箱子与储罐都是这种写法。
fn assemble(version: u8, count: u32, body: &[u8]) -> Vec<u8> {
    let mut out = vec![version];
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(body);
    out
}

fn record_count(records: usize) -> Result<u32, SaveError> {
    u32::try_from(records).map_err(|_| SaveError::Corrupt("记录数超出上限".into()))
}

/// 按空间页写一个记录域，每页自身就是一份整域形态。返回实际重写的页数；整域写法返回 0。
///
/// `records` 按整域写法的顺序给出，每条是坐标开头的完整记录。
pub fn write_records(
    store: &mut dyn StateStore,
    domain: &str,
    version: u8,
    records: &[(BlockPos, Vec<u8>)],
    ledger: &mut PageLedger,
) -> Result<usize, SaveError> {
    let mut buckets: BTreeMap<u64, (usize, Vec<u8>)> = BTreeMap::new();
    for (pos, record) in records {
        let key = if store.immutable_generations() {
            page_of(*pos)
        } else {
            0
        };
        let bucket = buckets.entry(key).or_default();
        bucket.0 += 1;
        bucket.1.extend_from_slice(record);
    }
    if !store.immutable_generations() {
        let (n, body) = buckets.remove(&0).unwrap_or_default();
        store.write_state(domain, &assemble(version, record_count(n)?, &body))?;
        return Ok(0);
    }
    let mut pages = BTreeMap::new();
    for (key, (n, body)) in buckets {
        pages.insert(key, assemble(version, record_count(n)?, &body));
    }
    write_buckets(store, domain, &[version], pages, ledger)
}

/// 把记录域的页目录拼回整域形态，返回拼好的字节和页账本。
/// `read` 用来取各页所在的域。
pub fn join_records(
    domain: &str,
    directory: &[u8],
    read: &mut ReadDomain<'_>,
) -> Result<(Vec<u8>, PageLedger), SaveError> {
    let saved = read_paged_with(read, domain, directory)?;
    let corrupt = |why: &str| SaveError::Corrupt(format!("{domain}：{why}"));
    let &[version] = saved.root.as_slice() else {
        return Err(corrupt("页目录缺版本"));
    };
    let (mut count, mut body) = (0u32, Vec::new());
    for (key, _, page) in &saved.pages {
        let (head, mut records) = page.split_at_checked(5).ok_or_else(|| corrupt("页太短"))?;
        let records_in_page = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
        let [x, y, z] = mw_coord::take3(&mut records).map_err(|_| corrupt("页太短"))?;
        if head[0] != version || page_of(BlockPos::new(x, y, z)) != *key {
            return Err(corrupt("页版本或归属不符"));
        }
        count = count
            .checked_add(records_in_page)
            .ok_or_else(|| corrupt("记录数超出上限"))?;
        body.extend_from_slice(&page[5..]);
    }
    Ok((assemble(version, count, &body), saved.ledger))
}

/// 读一个记录域，总是交回整域形态。没存过返回 `None`。
pub fn read_records(
    store: &mut dyn StateStore,
    domain: &str,
    ledger: &mut PageLedger,
) -> Result<Option<Vec<u8>>, SaveError> {
    let Some(bytes) = store.read_state(domain)? else {
        return Ok(None);
    };
    if !is_page_directory(&bytes) {
        return Ok(Some(bytes));
    }
    let (whole, pages) = join_records(domain, &bytes, &mut |name| store.read_state(name))?;
    *ledger = pages;
    Ok(Some(whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_keys_split_space_including_negative_coordinates() {
        let at = |x, y, z| page_of(BlockPos::new(x, y, z));
        assert_eq!(at(0, 0, 0), at(31, 7, 31));
        assert_ne!(at(0, 0, 0), at(32, 0, 0));
        assert_ne!(at(0, 0, 0), at(0, 8, 0));
        assert_ne!(at(0, 0, 0), at(-1, 0, 0));
        assert_eq!(at(-1, -1, -1), at(-32, -8, -32));
        assert_ne!(at(1_000_000, 0, 0), at(-1_000_000, 0, 0));
    }
}
