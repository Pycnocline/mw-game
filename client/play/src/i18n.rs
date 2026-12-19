//! 转发客户端共享的语言表和查询接口。

#![forbid(unsafe_code)]

pub use mw_core::i18n::*;

/// 通过物品定义的稳定标识查找本地化显示名。
pub fn item_def_name(def: &mw_items::ItemDef) -> String {
    item_name(&def.key, &def.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(name: &str) -> Localizer {
        let mut l = default_localizer();
        l.set_locale(Locale::parse(name).unwrap());
        l
    }

    #[test]
    fn item_names_and_prompts_switch_between_zh_cn_and_en_us() {
        with_override(loc("zh_cn"), || {
            assert_eq!(item_name("log", "fallback"), "原木");
            assert_eq!(item_name("mod:unknown", "未知物"), "未知物");
            assert_eq!(crate::look_info::mining_line(0), "瞬间破坏");
        });
        with_override(loc("en_us"), || {
            assert_eq!(item_name("log", "fallback"), "Log");
            assert_eq!(item_name("wooden_pick", "fallback"), "Wooden Pickaxe");
            assert_eq!(item_name("mod:unknown", "Fallback Item"), "Fallback Item");
            assert_eq!(crate::look_info::mining_line(0), "Instant break");
            assert_eq!(crate::look_info::mining_line(1500), "Mine 1.5s");
            assert_eq!(
                crate::look_info::mining_line(mw_world::UNBREAKABLE),
                "Unbreakable"
            );
            assert_eq!(crate::Mode::Survival.label(), "Survival");
            assert_eq!(crate::Mode::Creative.label(), "Creative");
        });
    }
}
