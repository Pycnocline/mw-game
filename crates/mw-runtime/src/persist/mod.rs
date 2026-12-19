//! 世界与系统状态持久化。各系统独立编解码并通过版本迁移升级，未启用模块域原样保留。

mod codec;
mod slots;

use crate::system::Node;
use crate::world::World;
use codec::{decode_meta, encode_domain, encode_meta, CommitNode};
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
    remap: &crate::NameRemap,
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
        .restore_mapped(node.version, &data, remap)
        .map_err(|reason| SaveError::Restore {
            domain: node.name.into(),
            reason,
        })
}

pub(crate) fn save_world(world: &World, store: &mut dyn StateStore) -> Result<(), SaveError> {
    // 元数据损坏或版本过新时不能让之后每次存档都失败：把坏文件隔离，从槽 0 重新开始。
    let prev = match store.read_state(codec::META_DOMAIN)? {
        Some(bytes) => match decode_meta(&bytes) {
            Ok(meta) => Some(meta),
            Err(_) => {
                store.write_state(codec::QUARANTINE_DOMAIN, &bytes)?;
                None
            }
        },
        None => None,
    };

    // 旧编号只增不改：存档表（含停用模块）加上本次新名称，新名称追加在尾部。
    let tables = world
        .registry
        .merge_into(&world.persisted_tables)
        .map_err(|e| SaveError::Format(format!("名称表合并失败，{e:?}")))?;
    let slots = crate::NameRemap::build(&tables, &world.registry);
    let mut nodes = BTreeMap::new();
    let mut staged = Vec::new();
    for batch in &world.batches {
        for node in &batch.nodes {
            let slot = slots::next_slot(prev.as_ref(), node.name);
            let encoded = encode_domain(node, &slots);
            let checksum = slots::fnv1a64(&encoded);
            staged.push((slots::slot_key(node.name, slot), encoded));
            nodes.insert(
                node.name.to_owned(),
                CommitNode {
                    revision: node.revision,
                    due: node.due,
                    slot,
                    checksum,
                },
            );
        }
    }

    for (domain, &(revision, due)) in &world.kept_domains {
        let (slot, checksum) = slots::kept_slot_and_checksum(prev.as_ref(), domain, store)?;
        nodes.insert(
            domain.clone(),
            CommitNode {
                revision,
                due,
                slot,
                checksum,
            },
        );
    }

    // 先写全部活跃域的备用槽位，最后原子提交运行时元数据。
    for (key, bytes) in staged {
        store.write_state(&key, &bytes)?;
    }
    store.write_state(codec::META_DOMAIN, &encode_meta(world, &tables, &nodes))?;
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
    let remap = crate::NameRemap::build(&meta.tables, &world.registry);

    let mut active = BTreeSet::new();
    let mut staged = Vec::new();
    for (b_idx, batch) in world.batches.iter().enumerate() {
        for (n_idx, node) in batch.nodes.iter().enumerate() {
            active.insert(node.name.to_owned());
            // 只有元数据声明过的域才属于此存档。另一个世界留下的同名文件不能生效。
            if !meta.known_domains.contains(node.name) {
                continue;
            }
            let node_meta = meta
                .nodes
                .get(node.name)
                .ok_or_else(|| SaveError::Format(format!("缺少系统 {} 的调度记录", node.name)))?;
            let key = slots::slot_key(node.name, node_meta.slot);
            let bytes = store.read_state(&key)?.ok_or_else(|| SaveError::Restore {
                domain: node.name.into(),
                reason: "元数据声明的存档域缺失".into(),
            })?;
            if let Some(expected) = node_meta.checksum {
                let actual = slots::fnv1a64(&bytes);
                if actual != expected {
                    return Err(SaveError::Restore {
                        domain: node.name.into(),
                        reason: format!(
                            "存档域校验和不符，期望 {expected:#018x}，实际 {actual:#018x}"
                        ),
                    });
                }
            }
            let restored = restore_domain(node, &bytes, &world.migrations, &remap)?;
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
    world.persisted_tables = meta.tables;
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
