//! Built-in localization support for `mw-play`, backed by `mw_core::i18n`.
//!
//! Keeps `mw-play` decoupled from `mw-ui` and `mw-chat` by loading the default
//! resource pack catalogs (`zh_cn` and `en_us`) at compile time while allowing
//! hosts to switch locales or install pack overlays at runtime.
//!
//! Tests can use [`with_override`] to scope a locale or overlay to the current
//! thread without racing against parallel tests.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::sync::{OnceLock, RwLock};

pub use mw_core::i18n::{LangTable, Locale, Localizer, TextMsg, DEFAULT_LOCALE};

/// Built-in Simplified Chinese language catalog.
pub const BUILTIN_ZH_CN: &str = include_str!("../../../assets/packs/default/lang/zh_cn.txt");

/// Built-in English language catalog.
pub const BUILTIN_EN_US: &str = include_str!("../../../assets/packs/default/lang/en_us.txt");

static GLOBAL: OnceLock<RwLock<Localizer>> = OnceLock::new();

thread_local! {
    static OVERRIDE: RefCell<Option<Localizer>> = const { RefCell::new(None) };
}

fn global() -> &'static RwLock<Localizer> {
    GLOBAL.get_or_init(|| RwLock::new(default_localizer()))
}

/// Builds a fresh `Localizer` populated with the built-in `zh_cn` and `en_us`
/// catalogs, defaulting to `zh_cn` as both active and fallback locale.
pub fn default_localizer() -> Localizer {
    let zh = Locale::parse(DEFAULT_LOCALE).expect("default locale is valid");
    let en = Locale::parse("en_us").expect("en_us locale is valid");
    let mut loc = Localizer::new(zh.clone(), zh.clone());
    let zh_table = LangTable::from_text(BUILTIN_ZH_CN).expect("builtin zh_cn pack is valid");
    let en_table = LangTable::from_text(BUILTIN_EN_US).expect("builtin en_us pack is valid");
    loc.load_layer(&zh, &zh_table);
    loc.load_layer(&en, &en_table);
    loc
}

/// Replaces the global `Localizer`.
pub fn install(localizer: Localizer) {
    let mut guard = global().write().unwrap_or_else(|e| e.into_inner());
    *guard = localizer;
}

/// Merges a pack language layer into the global `Localizer`.
pub fn load_layer(locale: &Locale, table: &LangTable) {
    let mut guard = global().write().unwrap_or_else(|e| e.into_inner());
    guard.load_layer(locale, table);
}

/// Switches the active locale on the global `Localizer`.
pub fn set_locale(raw: &str) -> Result<(), String> {
    let loc = Locale::parse(raw)?;
    let mut guard = global().write().unwrap_or_else(|e| e.into_inner());
    guard.set_locale(loc);
    Ok(())
}

/// Returns the currently effective active locale.
pub fn locale() -> Locale {
    OVERRIDE.with(|cell| {
        if let Some(loc) = cell.borrow().as_ref() {
            return loc.locale().clone();
        }
        global()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .locale()
            .clone()
    })
}

/// Runs `f` with a thread-local `Localizer` override, restoring the previous
/// override afterward even if `f` panics.
pub fn with_override<R>(localizer: Localizer, f: impl FnOnce() -> R) -> R {
    struct Guard(Option<Localizer>);
    impl Drop for Guard {
        fn drop(&mut self) {
            OVERRIDE.with(|cell| {
                *cell.borrow_mut() = self.0.take();
            });
        }
    }
    let prev = OVERRIDE.with(|cell| cell.borrow_mut().replace(localizer));
    let _guard = Guard(prev);
    f()
}

/// Looks up `key` in the active localizer without recording missing keys.
pub fn tr(key: &str) -> String {
    OVERRIDE.with(|cell| {
        if let Some(loc) = cell.borrow().as_ref() {
            return loc.tr_peek(key);
        }
        global()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .tr_peek(key)
    })
}

/// Looks up `key` and interpolates `{name}` / positional `{0}` placeholders.
pub fn tr_args(key: &str, args: &[(&str, &str)]) -> String {
    OVERRIDE.with(|cell| {
        if let Some(loc) = cell.borrow().as_ref() {
            return loc.tr_args(key, args);
        }
        global()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .tr_args(key, args)
    })
}

/// Resolves an item display name by stable `key`, falling back to `default_name`
/// when no localization entry exists for `item.<key>`.
pub fn item_name(key: &str, default_name: &str) -> String {
    let lang_key = format!("item.{key}");
    let text = tr(&lang_key);
    if text == lang_key {
        default_name.to_owned()
    } else {
        text
    }
}

/// Resolves the localized display name of an [`mw_items::ItemDef`].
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
