use crate::fingers::Fingers;
use egui::{Event, Key as K, Modifiers, MouseWheelUnit, PointerButton, Pos2};
use mw_ui::{Button, Key, UiEvent};

/// 可改的按键。打字模式下这些键不触发，字符直接送入搜索框；
/// `None` 表示当前绑定无法映射为键盘键，不会回退触发默认键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyMap {
    pub inventory: Option<K>,
    pub recipes: Option<K>,
    pub swap_hands: Option<K>,
    /// 上面三个键各自要求的 `(ctrl, alt, shift)`；全假表示单键绑定，不挑修饰键。
    pub mods: [(bool, bool, bool); 3],
}

impl Default for KeyMap {
    fn default() -> Self {
        Self {
            inventory: Some(K::E),
            recipes: Some(K::U),
            swap_hands: Some(K::F),
            mods: [(false, false, false); 3],
        }
    }
}

fn parse_key(name: &str) -> Option<K> {
    match name {
        "BracketLeft" => Some(K::OpenBracket),
        "BracketRight" => Some(K::CloseBracket),
        "Backslash" => Some(K::Backslash),
        "Semicolon" => Some(K::Semicolon),
        "Quote" => Some(K::Quote),
        "Backquote" => Some(K::Backtick),
        "Comma" => Some(K::Comma),
        "Period" => Some(K::Period),
        "Slash" => Some(K::Slash),
        "Minus" => Some(K::Minus),
        "Equal" => Some(K::Equals),
        "Space" => Some(K::Space),
        "Tab" => Some(K::Tab),
        "Insert" => Some(K::Insert),
        "Delete" => Some(K::Delete),
        "Home" => Some(K::Home),
        "End" => Some(K::End),
        "PageUp" => Some(K::PageUp),
        "PageDown" => Some(K::PageDown),
        "ArrowUp" => Some(K::ArrowUp),
        "ArrowDown" => Some(K::ArrowDown),
        "ArrowLeft" => Some(K::ArrowLeft),
        "ArrowRight" => Some(K::ArrowRight),
        other => {
            if let Some(letter) = other.strip_prefix("Key") {
                return (letter.len() == 1 && letter.as_bytes()[0].is_ascii_alphabetic())
                    .then(|| K::from_name(letter))
                    .flatten();
            }
            if other.starts_with("Digit") || other.starts_with("Numpad") {
                return K::from_name(other);
            }
            if let Some(num) = other.strip_prefix('F') {
                return (!num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| K::from_name(other))
                    .flatten();
            }
            K::from_name(other)
        }
    }
}

impl KeyMap {
    /// 由物理键名（`KeyE`、`F2`、`BracketLeft` 等）建键位表；
    /// 无法映射为键盘键的绑定保持为 `None`，不回退默认键。
    pub fn from_names(inventory: &str, recipes: &str, swap_hands: &str) -> Self {
        let split = [inventory, recipes, swap_hands].map(mw_keymap::split_chord);
        let [a, b, c] = split.map(|(_, _, _, key)| parse_key(key));
        Self {
            inventory: a,
            recipes: b,
            swap_hands: c,
            mods: split.map(|(ctrl, alt, shift, _)| (ctrl, alt, shift)),
        }
    }
}

const DOUBLE_CLICK_SECONDS: f64 = 0.4;
const DOUBLE_CLICK_PIXELS: f32 = 6.0;

/// egui 输入事件到界面事件的翻译器。记住上一次点击以识别双击。
#[derive(Debug)]
pub struct Translator {
    pub keys: KeyMap,
    scale: f32,
    last_press: Option<(f64, Pos2)>,
    fingers: Fingers,
}

fn number(key: K) -> Option<u8> {
    [
        K::Num1,
        K::Num2,
        K::Num3,
        K::Num4,
        K::Num5,
        K::Num6,
        K::Num7,
        K::Num8,
        K::Num9,
    ]
    .iter()
    .position(|k| *k == key)
    .map(|i| i as u8 + 1)
}

impl Translator {
    pub fn new(scale: f32) -> Self {
        Self {
            keys: KeyMap::default(),
            scale: scale.max(0.5),
            last_press: None,
            fingers: Fingers::default(),
        }
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.max(0.5);
    }

    /// `time` 为 egui 的单调时间（秒）。`typing` 为真时字母键作为文字输入。
    pub fn translate(&mut self, events: &[Event], time: f64, typing: bool) -> Vec<UiEvent> {
        let mut out = Vec::new();
        let scale = self.scale;
        let at = move |p: Pos2| UiEvent::Move {
            x: p.x / scale,
            y: p.y / scale,
        };
        for ev in &self.fingers.rewrite(events, time) {
            match ev {
                Event::PointerMoved(p) => out.push(at(*p)),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => {
                    let b = match button {
                        PointerButton::Primary => Button::Left,
                        PointerButton::Secondary => Button::Right,
                        PointerButton::Middle => Button::Middle,
                        _ => continue,
                    };
                    out.push(at(*pos));
                    if !*pressed {
                        out.push(UiEvent::Release { button: b });
                    } else if self.is_double(b, time, *pos) {
                        out.push(UiEvent::DoubleClick {
                            shift: modifiers.shift,
                        });
                    } else {
                        out.push(UiEvent::Press {
                            button: b,
                            shift: modifiers.shift,
                        });
                    }
                }
                Event::MouseWheel { unit, delta, .. } => {
                    let lines = match unit {
                        MouseWheelUnit::Line => delta.y,
                        _ => delta.y / 40.0,
                    };
                    let steps = lines.abs().ceil() as i32;
                    if steps > 0 {
                        out.push(UiEvent::Scroll(-lines.signum() as i32 * steps));
                    }
                }
                Event::Text(t) if typing => out.extend(t.chars().map(UiEvent::Char)),
                Event::Ime(egui::ImeEvent::Commit(t)) if typing => {
                    out.extend(t.chars().map(UiEvent::Char))
                }
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    out.extend(self.key(*key, *repeat, *modifiers, typing));
                }
                _ => {}
            }
        }
        out
    }

    fn is_double(&mut self, button: Button, time: f64, pos: Pos2) -> bool {
        if button != Button::Left {
            return false;
        }
        let double = self.last_press.is_some_and(|(t, p)| {
            time - t <= DOUBLE_CLICK_SECONDS && (pos - p).length() <= DOUBLE_CLICK_PIXELS
        });
        self.last_press = if double { None } else { Some((time, pos)) };
        double
    }

    /// 绑定的界面动作：组合键先认，修饰键要完全一致；单键绑定不挑修饰键。
    fn bound(&self, key: K, held: Modifiers) -> Option<Key> {
        let keys = &self.keys;
        let binds = [
            (keys.inventory, Key::Inventory),
            (keys.recipes, Key::Recipes),
            (keys.swap_hands, Key::SwapHands),
        ];
        let plain = (false, false, false);
        let held = (held.ctrl, held.alt, held.shift);
        let find = |want_plain: bool| {
            binds.iter().zip(keys.mods).find_map(|(&(k, event), m)| {
                let fits = if want_plain {
                    m == plain
                } else {
                    m != plain && m == held
                };
                (k == Some(key) && fits).then_some(event)
            })
        };
        find(false).or_else(|| find(true))
    }

    fn key(&self, key: K, repeat: bool, mods: Modifiers, typing: bool) -> Option<UiEvent> {
        let mapped = match key {
            // 安卓的返回键与 Esc 相同：关掉当前窗口，或打开暂停菜单。
            K::Escape | K::BrowserBack if !repeat => Key::Escape,
            K::Backspace => Key::Backspace,
            K::Tab if !repeat => Key::Tab,
            K::Enter if !repeat => Key::Enter,
            K::ArrowLeft => Key::Left,
            K::ArrowRight => Key::Right,
            K::ArrowUp => Key::Up,
            K::ArrowDown => Key::Down,
            _ if typing || repeat => return None,
            k => match self.bound(k, mods) {
                Some(event) => event,
                None => Key::Number(number(k)?),
            },
        };
        Some(UiEvent::Key(mapped))
    }
}
