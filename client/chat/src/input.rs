//! 输入行：带光标的单行文本编辑，和上下键翻历史。

#[derive(Clone, Debug, Default)]
pub struct InputLine {
    text: Vec<char>,
    cursor: usize,
    history: Vec<String>,
    /// 正在翻的历史位置，`None` 表示当前是新输入。
    browsing: Option<usize>,
    draft: String,
}

const MAX_LEN: usize = 256;
const MAX_HISTORY: usize = 50;

impl InputLine {
    /// 刚提交的那一行原文。
    pub fn last_submitted(&self) -> Option<&str> {
        self.history.last().map(String::as_str)
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// 光标位置，按字符数。
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set(&mut self, s: &str) {
        self.text = s.chars().take(MAX_LEN).collect();
        self.cursor = self.text.len();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.browsing = None;
    }

    /// 在光标处插入文字，控制字符丢弃，超长截断。
    pub fn insert(&mut self, s: &str) {
        for c in s.chars().filter(|c| !c.is_control()) {
            if self.text.len() >= MAX_LEN {
                break;
            }
            self.text.insert(self.cursor, c);
            self.cursor += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.text.remove(self.cursor);
        }
    }

    pub fn delete(&mut self) {
        if self.cursor < self.text.len() {
            self.text.remove(self.cursor);
        }
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.text.len());
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.text.len();
    }

    /// 取走本行并记入历史（空行和与上一条相同的行不记）。
    pub fn take(&mut self) -> String {
        let s = self.text();
        self.clear();
        if !s.trim().is_empty() && self.history.last() != Some(&s) {
            self.history.push(s.clone());
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
        }
        s
    }

    /// 上一条历史。
    pub fn older(&mut self) {
        let next = match self.browsing {
            None if self.history.is_empty() => return,
            None => {
                self.draft = self.text();
                self.history.len() - 1
            }
            Some(0) => 0,
            Some(i) => i - 1,
        };
        self.browsing = Some(next);
        let s = self.history[next].clone();
        self.set(&s);
    }

    /// 下一条历史，翻到头回到没发出的草稿。
    pub fn newer(&mut self) {
        match self.browsing {
            None => {}
            Some(i) if i + 1 < self.history.len() => {
                self.browsing = Some(i + 1);
                let s = self.history[i + 1].clone();
                self.set(&s);
            }
            Some(_) => {
                self.browsing = None;
                let d = std::mem::take(&mut self.draft);
                self.set(&d);
            }
        }
    }
}
