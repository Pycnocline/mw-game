//! 组合键的字符串写法。

/// 拼出组合键名。`key` 本身是修饰键时只返回它自己。
pub fn chord(ctrl: bool, alt: bool, shift: bool, key: &str) -> String {
    let is_modifier = ["Control", "Alt", "Shift"]
        .iter()
        .any(|p| key.starts_with(p));
    let mut out = String::new();
    if !is_modifier {
        for (on, name) in [(ctrl, "Ctrl+"), (alt, "Alt+"), (shift, "Shift+")] {
            if on {
                out.push_str(name);
            }
        }
    }
    out.push_str(key);
    out
}

/// 拆成 `(ctrl, alt, shift, 主键名)`。
pub fn split_chord(chord: &str) -> (bool, bool, bool, &str) {
    let (mut ctrl, mut alt, mut shift, mut rest) = (false, false, false, chord);
    loop {
        if let Some(r) = rest.strip_prefix("Ctrl+") {
            (ctrl, rest) = (true, r);
        } else if let Some(r) = rest.strip_prefix("Alt+") {
            (alt, rest) = (true, r);
        } else if let Some(r) = rest.strip_prefix("Shift+") {
            (shift, rest) = (true, r);
        } else {
            return (ctrl, alt, shift, rest);
        }
    }
}
