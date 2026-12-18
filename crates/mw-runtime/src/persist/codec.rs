//! 运行时元数据与系统存档域的二进制小端编解码。

use super::SaveError;
use crate::command::CommandLog;
use crate::registry::NameTable;
use crate::system::Node;
use crate::world::World;
use mw_save::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const META_DOMAIN: &str = "runtime-meta";
const META_VERSION: u32 = 1;

pub(super) struct NodeMeta {
    pub revision: u64,
    pub due: Option<u64>,
}

pub(super) struct MetaSnapshot {
    pub now_ms: u64,
    pub dropped_events: u64,
    pub tables: BTreeMap<String, NameTable>,
    pub commands: CommandLog,
    pub known_domains: BTreeSet<String>,
    pub nodes: BTreeMap<String, NodeMeta>,
}

pub(super) fn domain_key(id: &str) -> String {
    id.replace(':', "-")
}

pub(super) fn encode_domain(node: &Node) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(node.version).bytes(&node.system.save());
    w.finish()
}

pub(super) fn encode_meta(world: &World) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(META_VERSION)
        .u64(world.now_ms)
        .u64(world.dropped_events);

    let tables: Vec<_> = world.registry.tables().collect();
    w.u32(tables.len() as u32);
    for (kind, table) in tables {
        w.str(kind).u32(table.names().len() as u32);
        for name in table.names() {
            w.str(name);
        }
    }

    world.commands.encode(&mut w);

    let mut domains: BTreeSet<String> = world.kept_domains.keys().cloned().collect();
    let mut nodes: BTreeMap<String, (u64, Option<u64>)> = world.kept_domains.clone();
    for batch in &world.batches {
        for node in &batch.nodes {
            domains.insert(node.name.to_owned());
            nodes.insert(node.name.to_owned(), (node.revision, node.due));
        }
    }
    w.u32(domains.len() as u32);
    for domain in domains {
        w.str(&domain);
    }
    w.u32(nodes.len() as u32);
    for (name, (revision, due)) in nodes {
        w.str(&name).u64(revision);
        match due {
            Some(at) => w.u8(1).u64(at),
            None => w.u8(0).u64(0),
        };
    }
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
        let mut names = Vec::with_capacity(name_count);
        for _ in 0..name_count {
            names.push(r.str().map_err(SaveError::Format)?.to_owned());
        }
        let table = NameTable::from_names(names)
            .map_err(|e| SaveError::Format(format!("名称表 {kind} 无效，{e:?}")))?;
        tables.insert(kind, table);
    }
    let commands = CommandLog::decode(&mut r).map_err(SaveError::Format)?;
    let dom_count = r.u32().map_err(SaveError::Format)? as usize;
    let mut known_domains = BTreeSet::new();
    for _ in 0..dom_count {
        known_domains.insert(r.str().map_err(SaveError::Format)?.to_owned());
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
        nodes.insert(name, NodeMeta { revision, due });
    }
    if !r.is_empty() {
        return Err(SaveError::Format("运行时元数据末尾有多余字节".into()));
    }
    Ok(MetaSnapshot {
        now_ms,
        dropped_events,
        tables,
        commands,
        known_domains,
        nodes,
    })
}
