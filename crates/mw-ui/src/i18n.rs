//! 转发客户端共享的语言表和查询接口。

#![forbid(unsafe_code)]

pub use mw_core::i18n::*;

/// 通过物品定义的稳定标识查找本地化显示名。
pub fn item_def_name(def: &mw_items::ItemDef) -> String {
    item_name(&def.key, &def.name)
}

/// 全部物品的标准名和当前语言显示名，给指令查找和补全用。
pub fn item_names(reg: &mw_items::ItemRegistry) -> Vec<mw_core::names::Named> {
    reg.ids()
        .map(|i| {
            let def = reg.get(i);
            mw_core::names::Named::new(&def.key, item_def_name(def))
        })
        .collect()
}
