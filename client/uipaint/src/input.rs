use egui::{Event, Key as K, Modifiers, MouseWheelUnit, PointerButton, Pos2};
use mw_ui::{Button, Key, UiEvent};

/// 可改的按键。打字模式下这些键不触发，字符直接送入搜索框。
#[derive(Clone, Copy, Debug)]
pub struct KeyMap {
    pub inventory: K,
    pub recipes: K,
    pub swap_hands: K,
}

impl Default for KeyMap {
    fn default() -> Self {
        Self {
            inventory: K::E,
            recipes: K::U,
            swap_hands: K::F,
        }
    }
}

impl KeyMap {
    /// 由物理键名（`KeyE`、`F2` 这类）建键位表；认不出的键保持默认。
    pub fn from_names(inventory: &str, recipes: &str, swap_hands: &str) -> Self {
        let d = Self::default();
        let key = |name: &str, fallback: K| {
            let n = name.strip_prefix("Key").unwrap_or(name);
            let n = n.strip_prefix("Digit").unwrap_or(n);
            K::from_name(n).unwrap_or(fallback)
        };
        Self {
            inventory: key(inventory, d.inventory),
            recipes: key(recipes, d.recipes),
            swap_hands: key(swap_hands, d.swap_hands),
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
        for ev in events {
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

    fn key(&self, key: K, repeat: bool, _mods: Modifiers, typing: bool) -> Option<UiEvent> {
        let mapped = match key {
            K::Escape if !repeat => Key::Escape,
            K::Backspace => Key::Backspace,
            K::Tab if !repeat => Key::Tab,
            K::Enter if !repeat => Key::Enter,
            K::ArrowLeft => Key::Left,
            K::ArrowRight => Key::Right,
            K::ArrowUp => Key::Up,
            K::ArrowDown => Key::Down,
            _ if typing || repeat => return None,
            k if k == self.keys.inventory => Key::Inventory,
            k if k == self.keys.recipes => Key::Recipes,
            k if k == self.keys.swap_hands => Key::SwapHands,
            k => Key::Number(number(k)?),
        };
        Some(UiEvent::Key(mapped))
    }
}
