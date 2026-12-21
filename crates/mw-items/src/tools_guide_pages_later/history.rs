//! 指南历史与书签：返回上一页、浏览历史、书签；书签随存档保存。

use serde_json::{json, Value};

/// 存档里书签列表的键。
pub const BOOKMARK_KEY: &str = "guide_bookmarks";

/// 浏览轨迹与书签。轨迹最后一项是当前页。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    trail: Vec<String>,
    bookmarks: Vec<String>,
    cap: usize,
}

impl History {
    /// 新建，轨迹最多保留 `cap` 页（至少 1），超出时丢弃最早的。
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            ..Self::default()
        }
    }

    /// 打开一页。与当前页相同则不重复记录。
    pub fn visit(&mut self, page: &str) {
        if self.trail.last().map(String::as_str) == Some(page) {
            return;
        }
        self.trail.push(page.to_owned());
        if self.trail.len() > self.cap {
            self.trail.remove(0);
        }
    }

    /// 当前页。
    pub fn current(&self) -> Option<&str> {
        self.trail.last().map(String::as_str)
    }

    /// 返回上一页：丢掉当前页并返回新的当前页；只剩一页或为空时不动，返回 `None`。
    pub fn back(&mut self) -> Option<&str> {
        if self.trail.len() < 2 {
            return None;
        }
        self.trail.pop();
        self.current()
    }

    /// 浏览历史，最近的在前，含当前页。
    pub fn recent(&self) -> Vec<&str> {
        self.trail.iter().rev().map(String::as_str).collect()
    }

    /// 切换书签：没有则加入并返回 `true`，已有则移除并返回 `false`。
    pub fn toggle_bookmark(&mut self, page: &str) -> bool {
        match self.bookmarks.iter().position(|b| b == page) {
            Some(i) => {
                self.bookmarks.remove(i);
                false
            }
            None => {
                self.bookmarks.push(page.to_owned());
                true
            }
        }
    }

    /// 书签，按加入顺序。
    pub fn bookmarks(&self) -> &[String] {
        &self.bookmarks
    }

    /// 存档文本：只保存书签，不保存浏览轨迹。
    pub fn to_save(&self) -> String {
        json!({ BOOKMARK_KEY: self.bookmarks }).to_string()
    }

    /// 读档：重复项与 `known` 判定不存在的页面被丢弃；文本损坏时得到空书签。
    pub fn from_save(text: &str, cap: usize, known: impl Fn(&str) -> bool) -> Self {
        let mut h = Self::new(cap);
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        for id in v[BOOKMARK_KEY].as_array().into_iter().flatten() {
            if let Some(id) = id.as_str() {
                if known(id) && !h.bookmarks.iter().any(|b| b == id) {
                    h.bookmarks.push(id.to_owned());
                }
            }
        }
        h
    }
}
