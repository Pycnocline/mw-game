//! 单个系统存档域的版本校验、迁移链执行与带句柄重映射的状态还原。

use super::SaveError;
use crate::system::Node;
use mw_migrate::{Context as MigrateCtx, Payload, Registry as Migrations, Scope};
use mw_save::Reader;

pub(super) fn restore_domain(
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
