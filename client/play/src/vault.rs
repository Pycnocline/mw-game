//! 单机里的库网：状态本体在 `mw-vault-host`，这里接上存档会话、界面名称和玩家入口。

pub(crate) mod order;
pub(crate) mod pattern;

use crate::saving::Saving;
use mw_items::ItemRegistry;
pub use mw_mod_vault::disk_for;
use mw_vault::media::Medium;
use mw_vault::Key;
pub use mw_vault_host::VaultNet;
use mw_world::BlockRegistry;

/// 建库网状态，有存档时读回。读不出的域只提示，不中断开局。
pub(crate) fn open(
    blocks: &dyn BlockRegistry,
    saving: Option<&Saving>,
    items: &ItemRegistry,
) -> VaultNet {
    let mut vault = VaultNet::new(blocks);
    if let Some(s) = saving {
        for problem in s.with_store(|store| vault.load_state(store, items)) {
            eprintln!("存档里的库网状态读不出：{problem}");
        }
    }
    vault
}

/// 液体编号的显示名；查不到时写编号。
pub(crate) fn fluid_display(factory: Option<&mw_factory_host::FactoryState>, id: u32) -> String {
    match factory.and_then(|f| f.industry.fluid_key(id)) {
        Some(key) => crate::look_factory::fluid_name(key).unwrap_or_else(|| key.to_owned()),
        None => format!("#{id}"),
    }
}

/// 终端上一项的显示名。
pub(crate) fn display_name(items: &ItemRegistry, medium: Medium, key: Key) -> String {
    match medium {
        Medium::Item if (key as usize) < items.len() => {
            crate::i18n::item_def_name(items.get(mw_items::ItemId(key)))
        }
        _ => format!("#{key}"),
    }
}
