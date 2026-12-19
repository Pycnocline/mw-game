//! 世界与系统状态持久化。各系统独立编解码并通过版本迁移升级，未启用模块域原样保留。

mod codec;

use crate::registry::{NameTable, Registry};
use crate::system::Node;
use crate::world::World;
use codec::{decode_meta, domain_key, encode_domain, encode_meta};
use mw_migrate::{Context as MigrateCtx, Payload, Registry as Migrations, Scope};
use mw_save::{Reader, StateStore};
use std::collections::{BTreeMap, BTreeSet};

/// 存取世界状态失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    /// 底层存储读取或写入失败。
    Store(String),
    /// 运行时元数据格式损坏或无法识别。
    Format(String),
    /// 存档域版本高于当前代码支持的版本。
    FutureVersion {
        /// 出错的存档域名。
        domain: String,
        /// 存档中记录的版本号。
        found: u32,
        /// 当前代码支持的版本号。
        current: u32,
    },
    /// 版本迁移路径缺失或转换失败。
    Migration {
        /// 出错的存档域名。
        domain: String,
        /// 失败原因。
        reason: String,
    },
    /// 仍有未读事件，而事件无法序列化；只在安全边界存档时返回。
    PendingEvents {
        /// 仍在保留期内的事件数。
        count: usize,
    },
    /// 系统还原业务状态失败。
    Restore {
        /// 出错的存档域名。
        domain: String,
        /// 失败原因。
        reason: String,
    },
}

impl From<mw_save::SaveError> for SaveError {
    fn from(e: mw_save::SaveError) -> Self {
        Self::Store(e.to_string())
    }
}

/// 读档完成后返回的状态摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// 存档中存在但本次未启用的模块域，磁盘字节保持原样。
    pub kept_domains: Vec<String>,
}

fn restore_domain(
    node: &Node,
    raw: &[u8],
    migrations: &Migrations,
) -> Result<Box<dyn crate::system::Erased>, SaveError> {
    let mut r = Reader::new(raw);
    let found = r.u32().map_err(|e| SaveError::Restore {
        domain: node.name.into(),
        reason: e,
    })?;
    let payload = r
        .bytes()
        .map_err(|e| SaveError::Restore {
            domain: node.name.into(),
            reason: e,
        })?
        .to_vec();
    if !r.is_empty() {
        return Err(SaveError::Restore {
            domain: node.name.into(),
            reason: "域数据末尾有多余字节".into(),
        });
    }
    if found > node.version {
        return Err(SaveError::FutureVersion {
            domain: node.name.into(),
            found,
            current: node.version,
        });
    }
    let mut data = payload;
    if found < node.version {
        let steps = migrations
            .plan(&Scope::State(node.name.to_owned()), found, node.version)
            .map_err(|e| SaveError::Migration {
                domain: node.name.into(),
                reason: format!("{e:?}"),
            })?;
        let cx = MigrateCtx { meta_text: "" };
        let mut cur = Payload::State(data);
        for step in steps {
            cur = step.apply(cur, &cx).map_err(|e| SaveError::Migration {
                domain: node.name.into(),
                reason: format!("{e:?}"),
            })?;
        }
        data = match cur {
            Payload::State(bytes) => bytes,
            _ => {
                return Err(SaveError::Migration {
                    domain: node.name.into(),
                    reason: "迁移结果不是状态负载".into(),
                })
            }
        };
    }
    node.system
        .restore(node.version, &data)
        .map_err(|reason| SaveError::Restore {
            domain: node.name.into(),
            reason,
        })
}

pub(crate) fn save_world(world: &World, store: &mut dyn StateStore) -> Result<(), SaveError> {
    store.write_state(codec::META_DOMAIN, &encode_meta(world))?;
    for batch in &world.batches {
        for node in &batch.nodes {
            store.write_state(&domain_key(node.name), &encode_domain(node))?;
        }
    }
    Ok(())
}

pub(crate) fn load_world(
    world: &mut World,
    store: &mut dyn StateStore,
) -> Result<LoadReport, SaveError> {
    let Some(meta_bytes) = store.read_state(codec::META_DOMAIN)? else {
        return Ok(LoadReport::default());
    };
    let meta = decode_meta(&meta_bytes)?;
    verify_tables(&meta.tables, &world.registry)?;

    let mut active = BTreeSet::new();
    let mut staged = Vec::new();
    for (b_idx, batch) in world.batches.iter().enumerate() {
        for (n_idx, node) in batch.nodes.iter().enumerate() {
            active.insert(node.name.to_owned());
            // 只有元数据声明过的域才属于此存档。另一个世界留下的同名文件不能生效。
            if !meta.known_domains.contains(node.name) {
                continue;
            }
            let key = domain_key(node.name);
            let bytes = store.read_state(&key)?.ok_or_else(|| SaveError::Restore {
                domain: node.name.into(),
                reason: "元数据声明的存档域缺失".into(),
            })?;
            let restored = restore_domain(node, &bytes, &world.migrations)?;
            let node_meta = meta
                .nodes
                .get(node.name)
                .ok_or_else(|| SaveError::Format(format!("缺少系统 {} 的调度记录", node.name)))?;
            staged.push((b_idx, n_idx, restored, node_meta));
        }
    }

    let mut kept_map = BTreeMap::new();
    let mut kept_domains = Vec::new();
    for d in meta.known_domains {
        if !active.contains(&d) {
            let entry = meta
                .nodes
                .get(&d)
                .map_or((0, None), |m| (m.revision, m.due));
            kept_map.insert(d.clone(), entry);
            kept_domains.push(d);
        }
    }

    world.now_ms = meta.now_ms;
    world.dropped_events = meta.dropped_events;
    world.commands = meta.commands;
    world.kept_domains = kept_map;
    world.incoming.clear();
    for (b_idx, n_idx, restored, node_meta) in staged {
        let node = &mut world.batches[b_idx].nodes[n_idx];
        node.system = restored;
        node.dirty = false;
        node.out.clear();
        node.revision = node_meta.revision;
        node.due = node_meta.due;
        if let Some(entry) = world.views.get_mut(node.name) {
            entry.0 = node.revision;
            entry.1 = node.system.snapshot();
        }
    }

    // 新启用的模块和停用过的模块可能持有早于本次存档的预约。
    // 不能把整个世界拉回旧时刻。休眠保持不变，逾期预约在下一毫秒处理一次。
    for node in world.batches.iter_mut().flat_map(|batch| &mut batch.nodes) {
        if node.due.is_some_and(|due| due <= world.now_ms) {
            node.due = world.now_ms.checked_add(1);
        }
    }
    Ok(LoadReport { kept_domains })
}

fn verify_tables(saved: &BTreeMap<String, NameTable>, current: &Registry) -> Result<(), SaveError> {
    for (kind, table) in saved {
        if let Some(cur) = current.names(kind) {
            let _ = table.remap_to(cur);
        }
    }
    Ok(())
}
