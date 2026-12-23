//! 斜杠命令补全候选，从 [`crate::spec`] 拆出以控制单文件行数。

use crate::spec::{allowed_specs, find};

const MODES: &[&str] = &["survival", "creative"];
const TIMES: &[&str] = &["set", "add", "query", "stop", "start"];
const TIME_VALUES: &[&str] = &["day", "noon", "night", "midnight", "sunrise", "sunset"];
const WEATHERS: &[&str] = &["clear", "rain", "thunder"];
const SWITCH: &[&str] = &["on", "off"];
const WAYPOINT: &[&str] = &["add", "remove", "list"];
const SELECTORS: &[&str] = &["@s"];

/// 输入行的补全候选（整行替换后的样子），按字母排序。只补全命令名、固定选项词和 `@s` 选择器。
pub fn suggest(line: &str) -> Vec<String> {
    suggest_for(line, true)
}

/// 同 [`suggest`]，但按是否允许作弊过滤顶层命令名和 `/help` 参数。
pub fn suggest_for(line: &str, allow_cheats: bool) -> Vec<String> {
    if let Some(out) = crate::edit::try_suggest(line, allow_cheats) {
        return out;
    }
    let Some(body) = line.strip_prefix('/') else {
        return Vec::new();
    };
    let ends_space = body.ends_with(char::is_whitespace);
    let words: Vec<&str> = body.split_whitespace().collect();
    let (head, done, partial) = match (words.len(), ends_space) {
        (0, _) => (None, 0, ""),
        (1, false) => (None, 0, words[0]),
        (n, true) => (Some(words[0]), n, ""),
        (n, false) => (Some(words[0]), n - 1, words[n - 1]),
    };
    let pool: Vec<&str> = match head {
        None => allowed_specs(allow_cheats).map(|s| s.name).collect(),
        Some(h) => match (find(h).map(|s| s.name), done) {
            (Some("gamemode"), 1) => MODES.to_vec(),
            (Some("time"), 1) => TIMES.to_vec(),
            (Some("time"), 2) if words.get(1) == Some(&"set") => TIME_VALUES.to_vec(),
            (Some("weather"), 1) => WEATHERS.to_vec(),
            (Some("fly" | "minimap" | "cheats"), 1) => SWITCH.to_vec(),
            (Some("waypoint"), 1) => WAYPOINT.to_vec(),
            (Some("forceload"), 1) => crate::forceload::SUBCMDS.to_vec(),
            (Some("tp" | "give"), 1) => SELECTORS.to_vec(),
            (Some("help"), 1) => allowed_specs(allow_cheats).map(|s| s.name).collect(),
            _ => Vec::new(),
        },
    };
    let prefix: String = if done == 0 {
        "/".into()
    } else {
        format!("/{} ", words[..done].join(" "))
    };
    let mut out: Vec<String> = pool
        .into_iter()
        .filter(|w| w.starts_with(&partial.to_lowercase()))
        .map(|w| format!("{prefix}{w}"))
        .collect();
    out.sort();
    out
}
