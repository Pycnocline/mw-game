//! Built-in localization support for `mw-ui`, backed by `mw_core::i18n`.
//!
//! Loads the default resource pack catalogs (`zh_cn` and `en_us`) at compile
//! time so UI rendering works without filesystem access, while allowing hosts
//! to switch locales or overlay resource-pack layers at runtime.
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

/// Builds a `Localizer` from the built-in catalogs, overlays `(locale, table)`
/// layers in order, and activates `locale_name` (falling back to
/// [`DEFAULT_LOCALE`] if invalid). Missing keys still fall back to
/// [`DEFAULT_LOCALE`].
pub fn build_localizer(locale_name: &str, overlays: &[(&Locale, &LangTable)]) -> Localizer {
    let mut loc = default_localizer();
    let fallback = Locale::parse(DEFAULT_LOCALE).expect("default locale is valid");
    let active = Locale::parse(locale_name).unwrap_or(fallback);
    for (target, table) in overlays {
        loc.load_layer(target, table);
    }
    loc.set_locale(active);
    loc
}

/// Replaces the global `Localizer` (for example after loading pack overlays).
pub fn install(localizer: Localizer) {
    let mut guard = global().write().unwrap_or_else(|e| e.into_inner());
    *guard = localizer;
}

/// Rebuilds and installs the global `Localizer` from built-in catalogs,
/// `overlays`, and `locale_name` (falling back to [`DEFAULT_LOCALE`]).
pub fn reload(locale_name: &str, overlays: &[(&Locale, &LangTable)]) {
    install(build_localizer(locale_name, overlays));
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

/// Switches the active locale on the thread-local override if present, or on
/// the global `Localizer` otherwise. Keeps parallel tests isolated.
pub fn sync_locale(raw: &str) {
    let Ok(loc) = Locale::parse(raw) else {
        return;
    };
    let updated_local = OVERRIDE.with(|cell| {
        if let Some(local) = cell.borrow_mut().as_mut() {
            local.set_locale(loc.clone());
            true
        } else {
            false
        }
    });
    if !updated_local {
        let mut guard = global().write().unwrap_or_else(|e| e.into_inner());
        guard.set_locale(loc);
    }
}

/// Returns the currently effective active locale (thread override or global).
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

/// Renders a structured `TextMsg` using the active localizer.
pub fn format_msg(msg: &TextMsg) -> String {
    OVERRIDE.with(|cell| {
        if let Some(loc) = cell.borrow().as_ref() {
            return loc.format_msg(msg);
        }
        global()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .format_msg(msg)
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
