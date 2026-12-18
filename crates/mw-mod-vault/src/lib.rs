//! 库网、盘架、存储介质与访问权限接线模块。
//!
//! 仅依赖 `mw-runtime`、`mw-vault`、`mw-vault-site` 与 `mw-world`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 负责线缆与控制核拓扑管理、盘架插拔与容灾守恒、权限表校验、`VaultChanged` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod system;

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
        b.system(VaultSystem::empty())
    }
}
