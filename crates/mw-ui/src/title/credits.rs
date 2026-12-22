//! 致谢页：显示仓库根目录 `CREDITS.md` 的内容，可切到开源许可证全文
//! `THIRD_PARTY_LICENSES.txt`。两份内容都只维护仓库里那一份，这里只做排版和滚动。

use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::widgets::{button, panel};

const SOURCE: &str = include_str!("../../../../CREDITS.md");
const LICENSES: &str = include_str!("../../../../THIRD_PARTY_LICENSES.txt");
const LINE: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Heading,
    Body,
}

/// 把 `[文字](地址)` 换成文字，去掉行内代码标记。
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        let Some(mid) = rest[open..].find("](").map(|i| open + i) else {
            break;
        };
        let Some(end) = rest[mid..].find(')').map(|i| mid + i) else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..mid]);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.replace('`', "")
}

fn char_width(c: char) -> f32 {
    if c.is_ascii() {
        7.0
    } else {
        12.5
    }
}

/// 按估算宽度折行；英文尽量在空格处断开。
fn wrap(text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let (mut line, mut used) = (String::new(), 0.0);
    for c in text.chars() {
        if used + char_width(c) > width && !line.is_empty() {
            let cut = match line.rfind(' ') {
                Some(i) if c.is_ascii() && c != ' ' && i > 0 => i + 1,
                _ => line.len(),
            };
            let tail = line.split_off(cut);
            used = tail.chars().map(char_width).sum();
            lines.push(std::mem::replace(&mut line, tail));
        }
        line.push(c);
        used += char_width(c);
    }
    lines.push(line);
    lines
}

/// 文档转成排好版的行。一级标题由面板标题代替。
pub(super) fn layout(source: &str, width: f32) -> Vec<(Kind, String)> {
    let mut out = Vec::new();
    for raw in source.lines().filter(|l| !l.starts_with("# ")) {
        if let Some(h) = raw.strip_prefix("## ") {
            out.push((Kind::Heading, plain(h)));
        } else if raw.is_empty() {
            if out
                .last()
                .is_some_and(|(_, l): &(Kind, String)| !l.is_empty())
            {
                out.push((Kind::Body, String::new()));
            }
        } else {
            let text = match raw.strip_prefix("- ") {
                Some(item) => format!("· {}", plain(item)),
                None => plain(raw),
            };
            out.extend(wrap(&text, width).into_iter().map(|l| (Kind::Body, l)));
        }
    }
    out
}

/// 许可证全文原样折行。界面字体缺的几个字符换成可显示的写法，文件本身不改。
fn license_layout(source: &str, width: f32) -> Vec<(Kind, String)> {
    let shown = source
        .replace('©', "(C)")
        .replace('ł', "l")
        .replace('ń', "n");
    shown
        .lines()
        .flat_map(|l| wrap(&l.replace('\t', "    "), width))
        .map(|l| (Kind::Body, l))
        .collect()
}

pub(super) struct CreditsPage {
    size: (f32, f32),
    pointer: (f32, f32),
    lines: Vec<(Kind, String)>,
    scroll: usize,
    licenses: bool,
}

impl CreditsPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        let mut page = Self {
            size,
            pointer: (0.0, 0.0),
            lines: Vec::new(),
            scroll: 0,
            licenses: false,
        };
        page.set_size(size);
        page
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        let width = self.panel_rect().w - 2.0 * PAD - 8.0;
        self.lines = if self.licenses {
            license_layout(LICENSES, width)
        } else {
            layout(SOURCE, width)
        };
        self.scroll = self.scroll.min(self.max_scroll());
    }

    pub(super) fn reset(&mut self) {
        if self.licenses {
            self.toggle();
        }
        self.scroll = 0;
    }

    /// 在致谢名单和许可证全文之间切换。
    fn toggle(&mut self) {
        self.licenses = !self.licenses;
        self.scroll = 0;
        self.set_size(self.size);
    }

    fn panel_rect(&self) -> Rect {
        let w = (self.size.0 - 40.0).clamp(360.0, 720.0);
        let h = (self.size.1 - 24.0).max(240.0);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn back_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.right() - PAD - 88.0, p.bottom() - PAD - 26.0, 88.0, 26.0)
    }

    fn toggle_rect(&self) -> Rect {
        let b = self.back_rect();
        Rect::new(b.x - 96.0, b.y, 88.0, b.h)
    }

    fn visible(&self) -> usize {
        ((self.panel_rect().h - 28.0 - 26.0 - 2.0 * PAD) / LINE).max(1.0) as usize
    }

    fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(self.visible())
    }

    fn scroll_by(&mut self, d: i64) {
        self.scroll = (self.scroll as i64 + d).clamp(0, self.max_scroll() as i64) as usize;
    }

    /// 返回真表示关闭本页。
    pub(super) fn event(&mut self, ev: &UiEvent) -> bool {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => self.scroll_by(i64::from(d) * 3),
            UiEvent::Key(Key::Up) => self.scroll_by(-1),
            UiEvent::Key(Key::Down) => self.scroll_by(1),
            UiEvent::Key(Key::PrevPage) => self.scroll_by(-(self.visible() as i64)),
            UiEvent::Key(Key::NextPage) => self.scroll_by(self.visible() as i64),
            UiEvent::Key(Key::Left | Key::Right | Key::Tab) => self.toggle(),
            UiEvent::Key(Key::Escape | Key::Enter) => return true,
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if self.toggle_rect().contains(x, y) {
                    self.toggle();
                }
                return self.back_rect().contains(x, y);
            }
            _ => {}
        }
        false
    }

    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        let (title, other) = if self.licenses {
            ("ui.title.licenses", "ui.title.credits")
        } else {
            ("ui.title.credits", "ui.title.licenses")
        };
        panel(out, p, &crate::i18n::tr(title));
        let top = p.y + 28.0;
        let shown = self.lines.iter().skip(self.scroll).take(self.visible());
        for (i, (kind, line)) in shown.enumerate() {
            let (size, color) = match kind {
                Kind::Heading => (TITLE_SIZE, ACCENT),
                Kind::Body => (TEXT_SIZE, TEXT),
            };
            let y = top + i as f32 * LINE;
            out.text(p.x + PAD, y, line.clone(), size, color, Align::Left);
        }
        if self.max_scroll() > 0 {
            let track = Rect::new(p.right() - 8.0, top, 4.0, self.visible() as f32 * LINE);
            let thumb = (track.h * self.visible() as f32 / self.lines.len() as f32).max(16.0);
            let at = (track.h - thumb) * self.scroll as f32 / self.max_scroll() as f32;
            out.fill(track, PANEL_EDGE);
            out.fill(
                Rect::new(track.x, track.y + at, track.w, thumb),
                PANEL_LIGHT,
            );
        }
        let r = self.toggle_rect();
        let over = r.contains(self.pointer.0, self.pointer.1);
        button(out, r, &crate::i18n::tr(other), over, true);
        let back = self.back_rect();
        let hover = back.contains(self.pointer.0, self.pointer.1);
        button(out, back, &crate::i18n::tr("ui.manage.back"), hover, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_become_their_text_and_long_lines_wrap() {
        assert_eq!(plain("- [甲](u)（乙）、[丙](v)：丁"), "- 甲（乙）、丙：丁");
        let lines = layout("# 标题\n\n## 一\n\n- [ab cd](u) efgh", 56.0);
        assert_eq!(lines[0], (Kind::Heading, "一".to_string()));
        assert!(lines.iter().skip(2).all(|(_, l)| l.len() <= 9), "{lines:?}");
    }

    #[test]
    fn last_line_is_reachable_and_escape_closes() {
        let mut page = CreditsPage::new((520.0, 340.0));
        for _ in 0..1000 {
            page.event(&UiEvent::Scroll(1));
        }
        assert_eq!(page.scroll + page.visible(), page.lines.len());
        assert!(page.event(&UiEvent::Key(Key::Escape)));
    }

    #[test]
    fn license_texts_open_from_the_button_and_reset_to_the_list() {
        let mut page = CreditsPage::new((720.0, 480.0));
        let list = page.lines.len();
        let r = page.toggle_rect();
        page.event(&UiEvent::Move {
            x: r.x + 1.0,
            y: r.y + 1.0,
        });
        assert!(!page.event(&UiEvent::Press {
            button: Button::Left,
            shift: false
        }));
        assert!(page.lines.iter().any(|(_, l)| l.contains("Apache License")));
        page.event(&UiEvent::Key(Key::NextPage));
        assert_eq!(page.scroll, page.visible());
        page.reset();
        assert_eq!((page.lines.len(), page.scroll), (list, 0));
    }
}
