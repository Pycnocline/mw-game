//! 键盘的即时状态：按着的修饰键、按下时翻译成了什么、改键时正在等的组合。

use winit::keyboard::KeyCode;

const MODIFIERS: [KeyCode; 6] = [
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

/// 修饰键与按住的键。
#[derive(Default)]
pub struct InputState {
    down: [bool; 6],
    /// 改键时按下、还没确定是单独绑它还是拿它组合的修饰键。
    pending: Option<KeyCode>,
    /// 按下时翻成的键，松开时照此撤销：中途放开修饰键或开关窗口不会卡键。
    held: Vec<(KeyCode, KeyCode)>,
}

impl InputState {
    /// 记录一次按下或松开。
    pub fn track(&mut self, key: KeyCode, down: bool) {
        if let Some(i) = MODIFIERS.iter().position(|m| *m == key) {
            self.down[i] = down;
        }
    }

    /// 左右任一 Ctrl 是否按着。
    pub fn ctrl(&self) -> bool {
        self.down[0] || self.down[1]
    }

    /// 这个键连同按着的修饰键叫什么。
    pub fn chord(&self, key: KeyCode) -> String {
        let shift = self.down[4] || self.down[5];
        let alt = self.down[2] || self.down[3];
        mw_keymap::chord(self.ctrl(), alt, shift, &format!("{key:?}"))
    }

    /// 改键监听中的一次按下或松开；凑出完整的键时返回它的名字。
    /// 修饰键要等松开才算单独绑定，按住它再按别的键就是组合。
    pub fn capture(&mut self, key: KeyCode, down: bool) -> Option<String> {
        if MODIFIERS.contains(&key) {
            if down {
                self.pending = Some(key);
                return None;
            }
            return (self.pending.take() == Some(key)).then(|| format!("{key:?}"));
        }
        if !down {
            return None;
        }
        self.pending = None;
        Some(self.chord(key))
    }

    /// 记下按下时翻成的键。
    pub fn press(&mut self, raw: KeyCode, mapped: KeyCode) {
        self.held.retain(|h| h.0 != raw);
        self.held.push((raw, mapped));
    }

    /// 松开时取回按下时翻成的键。
    pub fn release(&mut self, raw: KeyCode) -> Option<KeyCode> {
        let i = self.held.iter().position(|h| h.0 == raw)?;
        Some(self.held.swap_remove(i).1)
    }

    /// 失去焦点时松开的键收不到，全部忘掉。
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_modifier_binds_on_release_and_a_combo_binds_on_the_key() {
        let mut s = InputState::default();
        s.track(KeyCode::ControlLeft, true);
        assert_eq!(s.capture(KeyCode::ControlLeft, true), None);
        assert_eq!(s.capture(KeyCode::KeyG, true).as_deref(), Some("Ctrl+KeyG"));
        s.track(KeyCode::ControlLeft, false);
        assert_eq!(s.capture(KeyCode::ControlLeft, false), None);
        assert_eq!(s.capture(KeyCode::ShiftLeft, true), None);
        assert_eq!(
            s.capture(KeyCode::ShiftLeft, false).as_deref(),
            Some("ShiftLeft")
        );
    }
}
