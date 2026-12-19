//! 运行时元数据与系统存档域的二进制小端编解码。

use super::SaveError;
use crate::command::CommandLog;
use crate::module::SavedPacks;
use crate::registry::NameTable;
use crate::system::Node;
use crate::world::World;
use mw_save::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const META_DOMAIN: &str = "runtime-meta";
/// 读不出的运行时元数据被隔离到这里，留给人工或迁移工具检查。
pub(super) const QUARANTINE_DOMAIN: &str = "runtime-meta_corrupt";
const META_VERSION: u32 = 3;

pub(super) struct CommitNode {
    pub revision: u64,
    pub due: Option<u64>,
    pub slot: u8,
    pub checksum: u64,
}

pub(super) struct NodeMeta {
    pub revision: u64,
    pub due: Option<u64>,
    pub slot: u8,
    pub checksum: Option<u64>,
}

pub(super) struct MetaSnapshot {
    pub version: u32,
    pub now_ms: u64,
    pub dropped_events: u64,
    pub tables: BTreeMap<String, NameTable>,
    pub commands: CommandLog,
    pub known_domains: BTreeSet<String>,
    pub nodes: BTreeMap<String, NodeMeta>,
    pub saved_packs: SavedPacks,
}

pub(super) fn encode_domain(node: &Node, slots: &crate::NameRemap) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(node.version).bytes(&node.system.save_mapped(slots));
    w.finish()
}

pub(super) fn encode_meta(
    world: &World,
    tables: &BTreeMap<String, NameTable>,
    nodes: &BTreeMap<String, CommitNode>,
) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(META_VERSION)
        .u64(world.now_ms)
        .u64(world.dropped_events);

    w.u32(tables.len() as u32);
    for (kind, table) in tables {
        w.str(kind).u32(table.names().len() as u32);
        for name in table.names() {
            w.str(name);
        }
    }

    world.commands.encode(&mut w);

    w.u32(nodes.len() as u32);
    for domain in nodes.keys() {
        w.str(domain);
    }
    w.u32(nodes.len() as u32);
    for (name, meta) in nodes {
        w.str(name).u64(meta.revision);
        match meta.due {
            Some(at) => w.u8(1).u64(at),
            None => w.u8(0).u64(0),
        };
        w.u8(meta.slot).u64(meta.checksum);
    }
    world.saved_packs_for_save().encode(&mut w);
    w.finish()
}

pub(super) fn decode_meta(bytes: &[u8]) -> Result<MetaSnapshot, SaveError> {
    let mut r = Reader::new(bytes);
    let version = r.u32().map_err(SaveError::Format)?;
    if version > META_VERSION {
        return Err(SaveError::FutureVersion {
            domain: META_DOMAIN.into(),
            found: version,
            current: META_VERSION,
        });
    }
    if version == 0 {
        return Err(SaveError::Format("运行时元数据版本不能为零".into()));
    }
    let now_ms = r.u64().map_err(SaveError::Format)?;
    let dropped_events = r.u64().map_err(SaveError::Format)?;
    let kind_count = r.u32().map_err(SaveError::Format)? as usize;
    let mut tables = BTreeMap::new();
    for _ in 0..kind_count {
        let kind = r.str().map_err(SaveError::Format)?.to_owned();
        let name_count = r.u32().map_err(SaveError::Format)? as usize;
        let mut names = Vec::with_capacity(name_count.min(1024));
        for _ in 0..name_count {
            names.push(r.str().map_err(SaveError::Format)?.to_owned());
        }
        let table = if version >= 3 {
            NameTable::from_persisted(names)
        } else {
            NameTable::from_names(names)
        }
        .map_err(|e| SaveError::Format(format!("名称表 {kind} 无效，{e:?}")))?;
        if tables.insert(kind.clone(), table).is_some() {
            return Err(SaveError::Format(format!("名称表种类重复：{kind}")));
        }
    }
    let commands = CommandLog::decode(&mut r).map_err(SaveError::Format)?;
    let dom_count = r.u32().map_err(SaveError::Format)? as usize;
    let mut known_domains = BTreeSet::new();
    for _ in 0..dom_count {
        let domain = r.str().map_err(SaveError::Format)?.to_owned();
        if !known_domains.insert(domain.clone()) {
            return Err(SaveError::Format(format!("存档域重复：{domain}")));
        }
    }
    let node_count = r.u32().map_err(SaveError::Format)? as usize;
    let mut nodes = BTreeMap::new();
    for _ in 0..node_count {
        let name = r.str().map_err(SaveError::Format)?.to_owned();
        let revision = r.u64().map_err(SaveError::Format)?;
        let has_due = r.u8().map_err(SaveError::Format)?;
        let due_ms = r.u64().map_err(SaveError::Format)?;
        let due = match has_due {
            0 => None,
            1 => Some(due_ms),
            _ => return Err(SaveError::Format("唤醒标记非法".into())),
        };
        let (slot, checksum) = if version >= 2 {
            let slot = r.u8().map_err(SaveError::Format)?;
            if slot > 1 {
                return Err(SaveError::Format("存档槽位非法".into()));
            }
            let sum = r.u64().map_err(SaveError::Format)?;
            (slot, Some(sum))
        } else {
            (0, None)
        };
        if nodes
            .insert(
                name.clone(),
                NodeMeta {
                    revision,
                    due,
                    slot,
                    checksum,
                },
            )
            .is_some()
        {
            return Err(SaveError::Format(format!("系统调度记录重复：{name}")));
        }
    }
    let saved_packs = if version >= 3 {
        SavedPacks::decode(&mut r).map_err(SaveError::Format)?
    } else {
        SavedPacks::default()
    };
    if !r.is_empty() {
        return Err(SaveError::Format("运行时元数据末尾有多余字节".into()));
    }
    Ok(MetaSnapshot {
        version,
        now_ms,
        dropped_events,
        tables,
        commands,
        known_domains,
        nodes,
        saved_packs,
    })
}
