//! 按键名与鼠标键名映射：将协议字符串转为 `winit` 与 `egui` 按键类型。

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// 解析后的按键信息：物理键码、可选 egui 键与可选可打印文本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedKey {
    /// winit 物理键码。
    pub code: KeyCode,
    /// 对应 egui 键（功能键和字母数字）。
    pub egui: Option<egui::Key>,
    /// 若该键通常产生单个可打印字符（如字母、数字、空格、斜杠），提供其小写文本。
    pub text: Option<String>,
}

/// 把按键名字符串（如 `"Escape"`、`"KeyE"`、`"Space"`、`"Digit1"`）解析为 [`ParsedKey`]。
///
/// 大小写不敏感，并兼容常见别名（如 `"E"`、`"Esc"`、`"Return"`、`"Slash"`、`"`"`）。
pub fn parse_key(name: &str) -> Result<ParsedKey, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("按键名不能为空".into());
    }
    // 单字母简化别名："e" / "E" -> "KeyE"
    let normalized = if n.len() == 1 {
        let ch = n.chars().next().expect("len == 1");
        if ch.is_ascii_alphabetic() {
            format!("Key{}", ch.to_ascii_uppercase())
        } else if ch.is_ascii_digit() {
            format!("Digit{ch}")
        } else {
            match ch {
                ' ' => "Space".into(),
                '/' => "Slash".into(),
                '-' => "Minus".into(),
                '=' => "Equal".into(),
                ',' => "Comma".into(),
                '.' => "Period".into(),
                ';' => "Semicolon".into(),
                '\'' => "Quote".into(),
                '[' => "BracketLeft".into(),
                ']' => "BracketRight".into(),
                '\\' => "Backslash".into(),
                '`' => "Backquote".into(),
                _ => return Err(format!("不支持的按键名：{name}")),
            }
        }
    } else {
        n.to_string()
    };

    let (code, egui, text) = match normalized.as_str() {
        "Escape" | "Esc" => (KeyCode::Escape, Some(egui::Key::Escape), None),
        "Enter" | "Return" => (KeyCode::Enter, Some(egui::Key::Enter), None),
        "NumpadEnter" => (KeyCode::NumpadEnter, Some(egui::Key::Enter), None),
        "Space" => (KeyCode::Space, Some(egui::Key::Space), Some(" ")),
        "Tab" => (KeyCode::Tab, Some(egui::Key::Tab), None),
        "Backspace" => (KeyCode::Backspace, Some(egui::Key::Backspace), None),
        "Delete" => (KeyCode::Delete, Some(egui::Key::Delete), None),
        "Insert" => (KeyCode::Insert, Some(egui::Key::Insert), None),
        "Home" => (KeyCode::Home, Some(egui::Key::Home), None),
        "End" => (KeyCode::End, Some(egui::Key::End), None),
        "PageUp" => (KeyCode::PageUp, Some(egui::Key::PageUp), None),
        "PageDown" => (KeyCode::PageDown, Some(egui::Key::PageDown), None),
        "ArrowUp" | "Up" => (KeyCode::ArrowUp, Some(egui::Key::ArrowUp), None),
        "ArrowDown" | "Down" => (KeyCode::ArrowDown, Some(egui::Key::ArrowDown), None),
        "ArrowLeft" | "Left" => (KeyCode::ArrowLeft, Some(egui::Key::ArrowLeft), None),
        "ArrowRight" | "Right" => (KeyCode::ArrowRight, Some(egui::Key::ArrowRight), None),
        "ShiftLeft" | "Shift" => (KeyCode::ShiftLeft, None, None),
        "ShiftRight" => (KeyCode::ShiftRight, None, None),
        "ControlLeft" | "Ctrl" | "Control" => (KeyCode::ControlLeft, None, None),
        "ControlRight" => (KeyCode::ControlRight, None, None),
        "AltLeft" | "Alt" => (KeyCode::AltLeft, None, None),
        "AltRight" => (KeyCode::AltRight, None, None),
        "SuperLeft" | "Meta" => (KeyCode::SuperLeft, None, None),
        "SuperRight" => (KeyCode::SuperRight, None, None),
        "Slash" => (KeyCode::Slash, Some(egui::Key::Slash), Some("/")),
        "Minus" => (KeyCode::Minus, Some(egui::Key::Minus), Some("-")),
        "Equal" => (KeyCode::Equal, Some(egui::Key::Equals), Some("=")),
        "Comma" => (KeyCode::Comma, Some(egui::Key::Comma), Some(",")),
        "Period" => (KeyCode::Period, Some(egui::Key::Period), Some(".")),
        "Semicolon" => (KeyCode::Semicolon, Some(egui::Key::Semicolon), Some(";")),
        "Quote" => (KeyCode::Quote, Some(egui::Key::Quote), Some("'")),
        "BracketLeft" => (
            KeyCode::BracketLeft,
            Some(egui::Key::OpenBracket),
            Some("["),
        ),
        "BracketRight" => (
            KeyCode::BracketRight,
            Some(egui::Key::CloseBracket),
            Some("]"),
        ),
        "Backslash" => (KeyCode::Backslash, Some(egui::Key::Backslash), Some("\\")),
        "Backquote" => (KeyCode::Backquote, Some(egui::Key::Backtick), Some("`")),
        other => {
            if let Some(k) = parse_alpha_digit_fn(other) {
                return Ok(k);
            }
            return Err(format!("不支持的按键名：{name}"));
        }
    };
    Ok(ParsedKey {
        code,
        egui,
        text: text.map(str::to_string),
    })
}

fn parse_alpha_digit_fn(s: &str) -> Option<ParsedKey> {
    if let Some(rest) = s.strip_prefix("Key") {
        let ch = rest.chars().next()?;
        if rest.len() == 1 && ch.is_ascii_alphabetic() {
            let up = ch.to_ascii_uppercase();
            let code = match up {
                'A' => KeyCode::KeyA,
                'B' => KeyCode::KeyB,
                'C' => KeyCode::KeyC,
                'D' => KeyCode::KeyD,
                'E' => KeyCode::KeyE,
                'F' => KeyCode::KeyF,
                'G' => KeyCode::KeyG,
                'H' => KeyCode::KeyH,
                'I' => KeyCode::KeyI,
                'J' => KeyCode::KeyJ,
                'K' => KeyCode::KeyK,
                'L' => KeyCode::KeyL,
                'M' => KeyCode::KeyM,
                'N' => KeyCode::KeyN,
                'O' => KeyCode::KeyO,
                'P' => KeyCode::KeyP,
                'Q' => KeyCode::KeyQ,
                'R' => KeyCode::KeyR,
                'S' => KeyCode::KeyS,
                'T' => KeyCode::KeyT,
                'U' => KeyCode::KeyU,
                'V' => KeyCode::KeyV,
                'W' => KeyCode::KeyW,
                'X' => KeyCode::KeyX,
                'Y' => KeyCode::KeyY,
                'Z' => KeyCode::KeyZ,
                _ => return None,
            };
            let egui = egui::Key::from_name(&up.to_string());
            return Some(ParsedKey {
                code,
                egui,
                text: Some(up.to_ascii_lowercase().to_string()),
            });
        }
    }
    if let Some(rest) = s.strip_prefix("Digit") {
        let ch = rest.chars().next()?;
        if rest.len() == 1 && ch.is_ascii_digit() {
            let code = match ch {
                '0' => KeyCode::Digit0,
                '1' => KeyCode::Digit1,
                '2' => KeyCode::Digit2,
                '3' => KeyCode::Digit3,
                '4' => KeyCode::Digit4,
                '5' => KeyCode::Digit5,
                '6' => KeyCode::Digit6,
                '7' => KeyCode::Digit7,
                '8' => KeyCode::Digit8,
                '9' => KeyCode::Digit9,
                _ => return None,
            };
            let egui = egui::Key::from_name(&ch.to_string());
            return Some(ParsedKey {
                code,
                egui,
                text: Some(ch.to_string()),
            });
        }
    }
    if let Some(rest) = s.strip_prefix('F') {
        let n: u8 = rest.parse().ok()?;
        let (code, egui) = match n {
            1 => (KeyCode::F1, egui::Key::F1),
            2 => (KeyCode::F2, egui::Key::F2),
            3 => (KeyCode::F3, egui::Key::F3),
            4 => (KeyCode::F4, egui::Key::F4),
            5 => (KeyCode::F5, egui::Key::F5),
            6 => (KeyCode::F6, egui::Key::F6),
            7 => (KeyCode::F7, egui::Key::F7),
            8 => (KeyCode::F8, egui::Key::F8),
            9 => (KeyCode::F9, egui::Key::F9),
            10 => (KeyCode::F10, egui::Key::F10),
            11 => (KeyCode::F11, egui::Key::F11),
            12 => (KeyCode::F12, egui::Key::F12),
            _ => return None,
        };
        return Some(ParsedKey {
            code,
            egui: Some(egui),
            text: None,
        });
    }
    None
}

/// 解析鼠标按键名（默认左键）。
pub fn parse_mouse_button(
    name: Option<&str>,
) -> Result<(MouseButton, egui::PointerButton), String> {
    let raw = name.unwrap_or("left").trim().to_ascii_lowercase();
    match raw.as_str() {
        "left" | "mouseleft" | "primary" => Ok((MouseButton::Left, egui::PointerButton::Primary)),
        "right" | "mouseright" | "secondary" => {
            Ok((MouseButton::Right, egui::PointerButton::Secondary))
        }
        "middle" | "mousemiddle" => Ok((MouseButton::Middle, egui::PointerButton::Middle)),
        "back" | "mouseback" => Ok((MouseButton::Back, egui::PointerButton::Extra1)),
        "forward" | "mouseforward" => Ok((MouseButton::Forward, egui::PointerButton::Extra2)),
        other => Err(format!("不支持的鼠标按键：{other}")),
    }
}

/// 把绑定表里的按键字符串（如 `"KeyW"`、`"Ctrl+KeyW"`、`"MouseLeft"`）拆成物理键或鼠标键。
pub fn parse_bound_input(chord: &str) -> Option<BoundInput> {
    let plain = mw_keymap::split_chord(chord).3;
    match plain {
        "MouseLeft" => Some(BoundInput::Mouse(MouseButton::Left)),
        "MouseRight" => Some(BoundInput::Mouse(MouseButton::Right)),
        "MouseMiddle" => Some(BoundInput::Mouse(MouseButton::Middle)),
        other => parse_key(other).ok().map(|k| BoundInput::Key(k.code)),
    }
}

/// 绑定表中的输入目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundInput {
    /// 键盘物理键。
    Key(KeyCode),
    /// 鼠标按键。
    Mouse(MouseButton),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_keys_and_aliases() {
        let e = parse_key("KeyE").unwrap();
        assert_eq!(e.code, KeyCode::KeyE);
        assert_eq!(e.egui, Some(egui::Key::E));
        assert_eq!(e.text.as_deref(), Some("e"));
        assert_eq!(parse_key("e").unwrap().code, KeyCode::KeyE);
        assert_eq!(parse_key("Escape").unwrap().code, KeyCode::Escape);
        assert_eq!(parse_key("Esc").unwrap().code, KeyCode::Escape);
        assert_eq!(parse_key("Digit3").unwrap().code, KeyCode::Digit3);
        assert_eq!(parse_key("F6").unwrap().code, KeyCode::F6);
        assert_eq!(parse_key("/").unwrap().code, KeyCode::Slash);
        assert!(parse_key("NopeKey").is_err());
    }

    #[test]
    fn maps_mouse_buttons_and_bound_chords() {
        assert_eq!(parse_mouse_button(None).unwrap().0, MouseButton::Left);
        assert_eq!(
            parse_mouse_button(Some("right")).unwrap().0,
            MouseButton::Right
        );
        assert!(parse_mouse_button(Some("banana")).is_err());
        assert_eq!(
            parse_bound_input("Ctrl+KeyW"),
            Some(BoundInput::Key(KeyCode::KeyW))
        );
        assert_eq!(
            parse_bound_input("MouseRight"),
            Some(BoundInput::Mouse(MouseButton::Right))
        );
    }
}
