//! 转发客户端共享的语言表和查询接口。

#![forbid(unsafe_code)]

use crate::spec::Spec;
pub use mw_core::i18n::*;

/// 在当前语言与内置中文别名中匹配已转为小写的输入。
pub(crate) fn matches_alias(key: &str, word: &str) -> bool {
    let active = tr(key);
    if active.split(',').any(|a| a.trim() == word) {
        return true;
    }
    let fallback = default_localizer().tr_peek(key);
    fallback.split(',').any(|a| a.trim() == word)
}

impl Spec {
    /// Returns the localized command usage string.
    pub fn usage_text(&self) -> String {
        tr(&format!("chat.cmd.{}.usage", self.name))
    }

    /// Returns the localized command help description.
    pub fn help_text(&self) -> String {
        tr(&format!("chat.cmd.{}.help", self.name))
    }
}
