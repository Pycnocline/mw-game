//! 兑换界面的搜索、排序、收藏、显示方式与任务门槛。

use crate::Book;
use std::collections::BTreeSet;

/// 列表排序方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    /// 按名称。
    Name,
    /// 按价格从低到高。
    PriceAsc,
    /// 按价格从高到低。
    PriceDesc,
}

/// 显示方式：列表或图块。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// 列表。
    List,
    /// 图块。
    Tiles,
}

/// 搜索用的一行：条目 id、显示名与价格。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// 条目 id。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 单价。
    pub price: u32,
}

/// 兑换界面的收藏与显示偏好。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefs {
    /// 收藏的条目 id。
    pub favorites: BTreeSet<String>,
    /// 当前显示方式。
    pub layout: Layout,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            favorites: BTreeSet::new(),
            layout: Layout::List,
        }
    }
}

impl Prefs {
    /// 切换收藏，返回切换后是否已收藏。
    pub fn toggle_favorite(&mut self, id: &str) -> bool {
        if self.favorites.remove(id) {
            false
        } else {
            self.favorites.insert(id.to_owned());
            true
        }
    }

    /// 在列表与图块之间切换，返回切换后的显示方式。
    pub fn toggle_layout(&mut self) -> Layout {
        self.layout = match self.layout {
            Layout::List => Layout::Tiles,
            Layout::Tiles => Layout::List,
        };
        self.layout
    }
}

/// 按名称（忽略 ASCII 大小写的子串）搜索并排序，收藏的排在前面，同组内按 `sort`，再按 id 定序。
pub fn search<'a>(rows: &'a [Row], query: &str, sort: SortBy, prefs: &Prefs) -> Vec<&'a Row> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<&Row> = rows
        .iter()
        .filter(|r| r.name.to_lowercase().contains(&q))
        .collect();
    hits.sort_by(|a, b| {
        let fav = |r: &Row| !prefs.favorites.contains(&r.id);
        let key = match sort {
            SortBy::Name => a.name.cmp(&b.name),
            SortBy::PriceAsc => a.price.cmp(&b.price),
            SortBy::PriceDesc => b.price.cmp(&a.price),
        };
        fav(a).cmp(&fav(b)).then(key).then_with(|| a.id.cmp(&b.id))
    });
    hits
}

/// 条目还缺哪些任务：返回 `required` 里团队尚未完成的任务 id，按原顺序。
pub fn missing_quests<'a>(required: &'a [String], book: &Book) -> Vec<&'a str> {
    required
        .iter()
        .filter(|q| book.team_done(q).is_none())
        .map(String::as_str)
        .collect()
}

/// 有任务门槛的条目只在全部完成后出现。
pub fn gate_open(required: &[String], book: &Book) -> bool {
    missing_quests(required, book).is_empty()
}
