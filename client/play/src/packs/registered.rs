//! 取得玩法包在共享注册表里的内容声明，与服务端同一份。

/// 按清单标识取内容声明。对应特性开着时注册表一定登记了它，找不到是接线错误。
pub(crate) fn content(id: &str) -> &'static dyn mw_packs::PackContent {
    mw_packs::builtin()
        .get(id)
        .unwrap_or_else(|| panic!("pack {id} is registered when its feature is on"))
        .content
}
