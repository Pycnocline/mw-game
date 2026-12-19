//! 运行时存档域的双槽位键名映射、保留域解析与 64 位 FNV-1a 校验和工具。

use super::codec::MetaSnapshot;
use super::SaveError;
use mw_save::StateStore;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

pub(super) fn domain_key(id: &str) -> String {
    id.replace(':', "-")
}

pub(super) fn slot_key(id: &str, slot: u8) -> String {
    let base = domain_key(id);
    match slot {
        0 => base,
        1 => format!("{base}_alt"),
        _ => unreachable!("存档槽位仅支持 0 或 1"),
    }
}

pub(super) fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

pub(super) fn next_slot(prev: Option<&MetaSnapshot>, name: &str) -> u8 {
    match prev {
        None => 0,
        Some(meta) if meta.version == 1 => 1,
        Some(meta) => meta.nodes.get(name).map_or(0, |m| m.slot ^ 1),
    }
}

pub(super) fn kept_slot_and_checksum(
    prev: Option<&MetaSnapshot>,
    domain: &str,
    store: &mut dyn StateStore,
) -> Result<(u8, u64), SaveError> {
    let Some(meta) = prev else {
        // 元数据已丢失或被隔离时，保留域只能按槽 0 的现存文件认回。
        let bytes = store
            .read_state(&slot_key(domain, 0))?
            .ok_or_else(|| SaveError::Restore {
                domain: domain.to_owned(),
                reason: "缺少已提交的保留域元数据".into(),
            })?;
        return Ok((0, fnv1a64(&bytes)));
    };
    if let Some(entry) = meta.nodes.get(domain) {
        if let Some(checksum) = entry.checksum {
            return Ok((entry.slot, checksum));
        }
        // 旧版元数据不含校验和，升级时仅读取一次旧槽位以补全摘要。
        let bytes = store
            .read_state(&slot_key(domain, entry.slot))?
            .ok_or_else(|| SaveError::Restore {
                domain: domain.to_owned(),
                reason: "元数据声明的保留域缺失".into(),
            })?;
        return Ok((entry.slot, fnv1a64(&bytes)));
    }
    if meta.version == 1 && meta.known_domains.contains(domain) {
        let bytes = store
            .read_state(&slot_key(domain, 0))?
            .ok_or_else(|| SaveError::Restore {
                domain: domain.to_owned(),
                reason: "元数据声明的保留域缺失".into(),
            })?;
        return Ok((0, fnv1a64(&bytes)));
    }
    Err(SaveError::Restore {
        domain: domain.to_owned(),
        reason: "缺少已提交的保留域记录".into(),
    })
}
