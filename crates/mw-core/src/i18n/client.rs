//! 客户端共用的语言表。桌面宿主负责读取资源包，界面、聊天和游玩模块从同一处查询。

use super::{LangTable, Locale, Localizer, TextMsg, DEFAULT_LOCALE};
use std::cell::RefCell;
use std::sync::{LazyLock, RwLock};

/// 内置简体中文词条。
pub const BUILTIN_ZH_CN: &str = include_str!("../../../../assets/packs/default/lang/zh_cn.txt");
/// 内置英文词条。
pub const BUILTIN_EN_US: &str = include_str!("../../../../assets/packs/default/lang/en_us.txt");

static GLOBAL: LazyLock<RwLock<Localizer>> = LazyLock::new(|| RwLock::new(default_localizer()));

thread_local! {
    static OVERRIDE: RefCell<Option<Localizer>> = const { RefCell::new(None) };
}

/// 构造含两套内置词条的语言表，默认使用简体中文。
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

/// 在内置词条上依次叠加资源包。无效语言标识和缺失词条均回退到简体中文。
pub fn build_localizer(locale_name: &str, overlays: &[(&Locale, &LangTable)]) -> Localizer {
    let mut loc = default_localizer();
    for (target, table) in overlays {
        loc.load_layer(target, table);
    }
    if let Ok(active) = Locale::parse(locale_name) {
        loc.set_locale(active);
    }
    loc
}

/// 一次替换所有客户端模块使用的全局语言表。
pub fn install(localizer: Localizer) {
    *GLOBAL.write().unwrap_or_else(|e| e.into_inner()) = localizer;
}

/// 用内置词条及资源包覆盖层重新装配并安装全局语言表。
pub fn reload(locale_name: &str, overlays: &[(&Locale, &LangTable)]) {
    install(build_localizer(locale_name, overlays));
}

/// 向全局语言表叠加一层词条。
pub fn load_layer(locale: &Locale, table: &LangTable) {
    let mut guard = GLOBAL.write().unwrap_or_else(|e| e.into_inner());
    guard.load_layer(locale, table);
}

/// 切换全局语言，保留已加载的覆盖层。
pub fn set_locale(raw: &str) -> Result<(), String> {
    let loc = Locale::parse(raw)?;
    let mut guard = GLOBAL.write().unwrap_or_else(|e| e.into_inner());
    guard.set_locale(loc);
    Ok(())
}

/// 设置页使用的语言切换入口。优先修改当前线程的临时语言表，避免并行测试相互干扰。
pub fn sync_locale(raw: &str) {
    let Ok(loc) = Locale::parse(raw) else {
        return;
    };
    OVERRIDE.with(|cell| {
        if let Some(local) = cell.borrow_mut().as_mut() {
            local.set_locale(loc);
        } else {
            let mut guard = GLOBAL.write().unwrap_or_else(|e| e.into_inner());
            guard.set_locale(loc);
        }
    });
}

fn with_active<R>(read: impl FnOnce(&Localizer) -> R) -> R {
    OVERRIDE.with(|cell| {
        if let Some(local) = cell.borrow().as_ref() {
            read(local)
        } else {
            let guard = GLOBAL.read().unwrap_or_else(|e| e.into_inner());
            read(&guard)
        }
    })
}

/// 返回当前线程实际使用的语言。
pub fn locale() -> Locale {
    with_active(|loc| loc.locale().clone())
}

/// 在当前线程临时替换语言表，闭包正常结束或发生恐慌时均恢复上层设置。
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

/// 只读查询词条，缺失时按回退链查找。
pub fn tr(key: &str) -> String {
    with_active(|loc| loc.tr_peek(key))
}

/// 查询词条并填入命名参数或位置参数。
pub fn tr_args(key: &str, args: &[(&str, &str)]) -> String {
    with_active(|loc| loc.tr_args(key, args))
}

/// 使用当前语言格式化结构化提示。
pub fn format_msg(msg: &TextMsg) -> String {
    with_active(|loc| loc.format_msg(msg))
}

/// 按物品的稳定标识查找显示名，资源包未提供词条时沿用登记名。
pub fn item_name(key: &str, default_name: &str) -> String {
    let lang_key = format!("item.{key}");
    with_active(|loc| loc.lookup(&lang_key).unwrap_or(default_name).to_owned())
}
