//! Integration tests for `mw-chat` localization: zh_cn/en_us command help,
//! parse errors, Chinese input aliases under `en_us`, and pack overlays.

use mw_chat::i18n::{default_localizer, with_override, LangTable, Locale};
use mw_chat::*;

fn localizer_for(name: &str) -> mw_chat::i18n::Localizer {
    let mut loc = default_localizer();
    loc.set_locale(Locale::parse(name).unwrap());
    loc
}

#[test]
fn command_specs_and_errors_localize_for_zh_cn_and_en_us() {
    with_override(localizer_for("zh_cn"), || {
        for s in SPECS {
            assert!(!s.usage_text().is_empty());
            assert!(!s.help_text().is_empty());
            assert!(!s.help_text().starts_with("chat.cmd."));
        }
        assert!(parse("/nonsense").unwrap_err().contains("未知命令"));
        assert!(parse("/tp @a 0 0 0").unwrap_err().contains("@s（本人）"));
        assert!(parse("/give stone 0").unwrap_err().contains("数量要在"));
    });

    with_override(localizer_for("en_us"), || {
        for s in SPECS {
            assert!(!s.usage_text().is_empty());
            assert!(!s.help_text().is_empty());
            assert!(!s.help_text().starts_with("chat.cmd."));
        }
        assert!(parse("/nonsense").unwrap_err().contains("Unknown command"));
        assert!(parse("/tp @a 0 0 0")
            .unwrap_err()
            .contains("Only @s (self) selector"));
        assert!(parse("/give stone 0")
            .unwrap_err()
            .contains("Count must be between"));
        assert!(parse("/tp @s").unwrap_err().starts_with("Usage: "));
    });
}

#[test]
fn chinese_input_aliases_still_parse_in_en_us_locale() {
    with_override(localizer_for("en_us"), || {
        assert_eq!(parse("/fly 开"), Ok(Command::Fly(Some(true))));
        assert_eq!(parse("/fly 关"), Ok(Command::Fly(Some(false))));
        assert_eq!(parse("/gm 创造"), Ok(Command::Gamemode(GameMode::Creative)));
        assert_eq!(
            parse("/diet 轻松"),
            Ok(Command::Diet(Some(DietLevel::Relaxed)))
        );
    });
}

#[test]
fn chat_overlay_overrides_message_entry() {
    let mut loc = localizer_for("en_us");
    let en = Locale::parse("en_us").unwrap();
    let overlay = LangTable::from_text("chat.err.empty = Type a command first\n").unwrap();
    loc.load_layer(&en, &overlay);

    with_override(loc, || {
        assert_eq!(parse("/").unwrap_err(), "Type a command first");
    });
}
