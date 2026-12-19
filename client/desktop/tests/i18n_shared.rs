//! 独立测试进程保证安装全局语言表不会影响其他桌面测试。

use mw_chat::i18n as chat;
use mw_play::i18n as play;
use mw_ui::i18n as ui;

#[test]
fn one_install_and_switch_updates_ui_chat_and_gameplay() {
    let en = ui::Locale::parse("en_us").unwrap();
    let layer = ui::LangTable::from_text(
        "ui.title.new_world = Start\nchat.err.empty = Type a command\nitem.log = Timber\n",
    )
    .unwrap();
    ui::install(ui::build_localizer("en_us", &[(&en, &layer)]));
    assert_eq!(ui::tr("ui.title.new_world"), "Start");
    assert_eq!(mw_chat::parse("/").unwrap_err(), "Type a command");
    assert_eq!(play::item_name("log", "?"), "Timber");

    chat::set_locale("zh_cn").unwrap();
    assert_eq!(ui::tr("ui.title.new_world"), "新建世界");
    assert_eq!(play::item_name("log", "?"), "原木");
    ui::sync_locale("en_us");
    assert_eq!(chat::tr("chat.err.empty"), "Type a command");
    assert_eq!(play::item_name("log", "?"), "Timber");

    play::with_override(play::default_localizer(), || {
        assert_eq!(ui::locale().as_str(), "zh_cn");
        assert_eq!(chat::locale().as_str(), "zh_cn");
        ui::sync_locale("en_us");
        assert_eq!(play::item_name("log", "?"), "Log");
        assert_eq!(chat::tr("ui.title.new_world"), "New World");
        assert_eq!(
            std::thread::spawn(|| chat::tr("ui.title.new_world"))
                .join()
                .unwrap(),
            "Start"
        );
    });
    assert_eq!(ui::tr("ui.title.new_world"), "Start");
    assert_eq!(play::item_name("log", "?"), "Timber");
}
