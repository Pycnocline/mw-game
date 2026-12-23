//! 物流管网、箱罐与标签接线模块。
//!
//! 沙盒端点通过 `mw-machine` 接入同一工厂时钟，
//! 不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；通过确定性步进管理物品管、
//! 流体管、箱子、储罐与管道标签表的运行、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod cmd;
mod codec;
mod flow;
mod link_codec;
mod remove;
pub mod site;
mod snapshot;
mod system;
mod transfer;
mod types;

use mw_runtime::{BuildError, Builder, Module};

pub use system::LogisticsSystem;
pub use types::{ChestDiag, FreightChanged, ItemCount, LineView, LogisticsSnapshot, TankDiag};

/// 物流模块与系统共用的稳定标识。
pub const LOGISTICS_ID: &str = "base:logistics";

/// 将箱罐、物品与流体传输线及管道标签接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct LogisticsModule;

impl Module for LogisticsModule {
    fn id(&self) -> &'static str {
        LOGISTICS_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let registry = b.registry();
        registry.kind("block");
        let containers = site::chest_kinds::CHEST_KINDS
            .iter()
            .map(|s| s.0.to_owned())
            // 朝向是同一种方块的状态（`base:dock_in:east`），这里只登记方块本身。
            .filter(|name| name.matches(':').count() == 1)
            .chain(site::tanks::TANK_KINDS.iter().map(|s| s.0.to_owned()));
        let lines = (0..=mw_logistics::conduit::MAX_TIER).flat_map(|t| {
            let variants = mw_logistics::conduit::Variant::EXTRA
                .map(|v| mw_logistics::conduit::variant_name(v, t));
            [format!("base:pipe_t{t}"), format!("base:fluid_pipe_t{t}")]
                .into_iter()
                .chain(variants)
        });
        registry.ids(
            "block",
            containers
                .chain(lines)
                .chain(["base:belt".to_owned(), "base:belt_fast".to_owned()]),
        )?;
        registry.kind("item");
        registry.ids("item", ["base:labeler".to_owned()])?;
        b.system(LogisticsSystem::empty())
    }
}

fn valid_chest(slots: usize, limit: u32) -> bool {
    (1..=1024).contains(&slots) && limit > 0 && (slots as u32).checked_mul(limit).is_some()
}

fn valid_length(segs: usize) -> bool {
    (1..=1024).contains(&segs)
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "logistics",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["logistics"],
    domains: &[LOGISTICS_ID],
};
