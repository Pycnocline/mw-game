//! 库网、盘架、存储介质与访问权限接线模块。
//!
//!
//! 拆架和 `disk_eject` 均将盘及货物转为待装状态，按快照票号用 `disk_mount x y z slot id` 装回。
//! 运行时校验命令内的操作者与会话玩家一致。更改设备和盘位要求管理权限。
//! 仅依赖 `mw-runtime`、`mw-vault`、`mw-vault-site` 与 `mw-world`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 负责线缆与控制核拓扑管理、盘架插拔与容灾守恒、权限表校验、`VaultChanged` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod compute;
mod network;
mod system;
pub use compute::Compute;
use mw_vault::vault_block_names;
use mw_vault_site::role_of;
pub use network::{disk_for, Network};

use mw_runtime::{BuildError, Builder, Module};

pub use mw_vault::access::Perm;
pub use mw_vault::media::{Medium, Refusal};
pub use mw_vault_site::Role;
pub use system::{RackView, VaultChanged, VaultSnapshot, VaultSystem};

/// 库网与盘架模块共用的稳定标识。
pub const VAULT_ID: &str = "base:vault";

/// 将库网、盘架与权限系统接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct VaultModule;

impl Module for VaultModule {
    fn id(&self) -> &'static str {
        VAULT_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            vault_block_names().filter(|n| role_of(n).is_some()),
        )?;
        reg.kind("item");
        reg.ids(
            "item",
            (1..=mw_vault::media::MAX_DISK_TIER).flat_map(|i| {
                [
                    format!("base:vault_disk_{i}"),
                    format!("base:vault_disk_fluid_{i}"),
                ]
            }),
        )?;
        b.system(VaultSystem::empty())
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "vault",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["vault"],
    domains: &[VAULT_ID],
};
