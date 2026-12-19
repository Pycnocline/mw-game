//! 转发客户端共享的语言表和查询接口。

#![forbid(unsafe_code)]

pub use mw_core::i18n::*;

/// 通过物品定义的稳定标识查找本地化显示名。
pub fn item_def_name(def: &mw_items::ItemDef) -> String {
    item_name(&def.key, &def.name)
}
