//! `/weather` 与 `/time` 预设命令解析及补全测试。

use mw_chat::*;

#[test]
fn parses_weather_forms_and_rejects_invalid() {
    assert_eq!(
        parse("/weather clear").unwrap(),
        Command::Weather("clear".into())
    );
    assert_eq!(
        parse("/weather rain").unwrap(),
        Command::Weather("rain".into())
    );
    assert_eq!(
        parse("/weather thunder").unwrap(),
        Command::Weather("thunder".into())
    );
    assert_eq!(
        parse("/weather 晴").unwrap(),
        Command::Weather("clear".into())
    );
    assert_eq!(
        parse("/weather 雨").unwrap(),
        Command::Weather("rain".into())
    );
    assert_eq!(
        parse("/weather 雷").unwrap(),
        Command::Weather("thunder".into())
    );
    assert_eq!(
        parse("/weather pack:acid_rain").unwrap(),
        Command::Weather("pack:acid_rain".into())
    );
    assert!(parse("/weather").is_err());
    assert!(parse("/weather clear extra").is_err());
    assert!(parse("/weather banana").is_err());
    assert!(parse("/weather :missing_ns").is_err());
    assert!(parse("/weather missing_path:").is_err());
}

#[test]
fn weather_completion_and_time_presets() {
    assert_eq!(
        suggest("/weather "),
        vec!["/weather clear", "/weather rain", "/weather thunder"]
    );
    assert_eq!(suggest("/weather r"), vec!["/weather rain"]);
    assert!(!spec::suggest_for("/w", false).contains(&"/weather".into()));
    assert!(!spec::suggest_for("/help w", false).contains(&"/help weather".into()));

    for (arg, expected) in [
        ("sunrise", TimeValue::SUNRISE),
        ("day", TimeValue::DAY),
        ("noon", TimeValue::NOON),
        ("sunset", TimeValue::SUNSET),
        ("night", TimeValue::NIGHT),
        ("midnight", TimeValue::MIDNIGHT),
    ] {
        assert_eq!(
            parse(&format!("/time set {arg}")).unwrap(),
            Command::Time(TimeOp::Set(expected))
        );
    }
    assert_eq!(parse("/time query").unwrap(), Command::Time(TimeOp::Query));
    assert_eq!(
        parse("/time start").unwrap(),
        Command::Time(TimeOp::Freeze(false))
    );
}
