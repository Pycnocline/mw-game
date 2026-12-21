//! 分页系统的写出与读回。目录写在系统的域名下，元数据照常记目录的校验和。

use super::codec::{encode_meta, CommitNode, META_DOMAIN};
use super::{slots, SaveError};
use crate::system::Node;
use crate::world::World;
use mw_save::paged::{read_paged, write_paged, PageLedger};
use mw_save::{Reader, StateStore, Writer};
use std::collections::BTreeMap;

/// 写出分页系统、整域系统与元数据。有分页系统时放进一个分组，保证落在同一代；
/// 元数据最后写。
pub(super) fn commit(
    world: &World,
    store: &mut dyn StateStore,
    tables: &BTreeMap<String, crate::registry::NameTable>,
    remap: &crate::NameRemap,
    mut nodes: BTreeMap<String, CommitNode>,
    staged: Vec<(String, Vec<u8>)>,
    paged_nodes: Vec<&Node>,
) -> Result<(), SaveError> {
    let grouped = !paged_nodes.is_empty() && store.begin_group();
    let written = (|| {
        let mut ledgers = world.page_ledgers.lock().unwrap_or_else(|e| e.into_inner());
        for node in paged_nodes {
            let key = slots::domain_key(node.name);
            let ledger = ledgers.entry(node.name).or_default();
            let directory = save_node(node, &key, remap, store, ledger)?;
            if let Some(commit) = nodes.get_mut(node.name) {
                commit.checksum = slots::fnv1a64(&directory);
            }
        }
        for (key, bytes) in staged {
            store.write_state(&key, &bytes)?;
        }
        store.write_state(META_DOMAIN, &encode_meta(world, tables, &nodes))?;
        Ok::<(), SaveError>(())
    })();
    let ended = store.end_group(grouped, written.is_ok());
    written?;
    ended?;
    Ok(())
}

/// 写一个分页系统，返回目录字节。
fn save_node(
    node: &Node,
    key: &str,
    slots: &crate::NameRemap,
    store: &mut dyn StateStore,
    ledger: &mut PageLedger,
) -> Result<Vec<u8>, SaveError> {
    let paged = node.system.paged().expect("调用方已确认是分页系统");
    let mut root = Writer::new();
    root.u32(node.version).bytes(&paged.save_root(slots));
    let written = write_paged(
        store,
        key,
        &root.finish(),
        &paged.pages(),
        ledger,
        &mut |page| paged.save_page(page, slots),
    )?;
    Ok(written.directory)
}

/// 读回一个分页系统。分页域不走版本迁移，版本不符直接拒绝。
pub(super) fn restore_node(
    node: &Node,
    key: &str,
    directory: &[u8],
    remap: &crate::NameRemap,
    store: &mut dyn StateStore,
) -> Result<(Box<dyn crate::erased::Erased>, PageLedger), SaveError> {
    let restore_err = |reason: String| SaveError::Restore {
        domain: node.name.into(),
        reason,
    };
    let saved = read_paged(store, key, directory).map_err(|e| restore_err(e.to_string()))?;
    let mut r = Reader::new(&saved.root);
    let found = r.u32().map_err(restore_err)?;
    let root = r.bytes().map_err(restore_err)?;
    if found > node.version {
        return Err(SaveError::FutureVersion {
            domain: node.name.into(),
            found,
            current: node.version,
        });
    }
    if found < node.version {
        return Err(SaveError::Migration {
            domain: node.name.into(),
            reason: "分页域没有版本迁移".into(),
        });
    }
    let system = node
        .system
        .restore_paged(node.version, root, &saved.pages, remap)
        .map_err(restore_err)?;
    Ok((system, saved.ledger))
}
