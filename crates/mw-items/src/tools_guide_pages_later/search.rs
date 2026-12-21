//! 指南搜索：在全部指南页中按关键字查找，结果带摘要与所在章节。

use super::pages::PageClass;

/// 一页指南的可搜索内容，由调用方从游戏数据装配。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// 页面标识。
    pub id: String,
    /// 页面所属分类。
    pub class: PageClass,
    /// 所在章节名。
    pub section: String,
    /// 页面标题。
    pub title: String,
    /// 页面正文纯文本。
    pub body: String,
}

/// 一条搜索结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// 命中的页面标识。
    pub page: String,
    /// 页面所在章节。
    pub section: String,
    /// 页面标题。
    pub title: String,
    /// 摘要：首个命中词前后各 `radius` 个字符，被截断的一侧加省略号。
    pub summary: String,
}

/// 按关键字搜索全部页面，不论是否已解锁。关键字以空白分隔，忽略大小写，
/// 必须全部出现在标题或正文里；空查询返回空。标题命中的词多的排前面，
/// 同分保持页面原顺序。`radius` 是摘要窗口半径（字符数）。
pub fn search(pages: &[Page], query: &str, radius: usize) -> Vec<Hit> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, usize, Hit)> = Vec::new();
    for (order, p) in pages.iter().enumerate() {
        let (title, body) = (p.title.to_lowercase(), p.body.to_lowercase());
        if !terms
            .iter()
            .all(|t| title.contains(t.as_str()) || body.contains(t.as_str()))
        {
            continue;
        }
        let in_title = terms.iter().filter(|t| title.contains(t.as_str())).count();
        scored.push((in_title, order, hit(p, &body, &terms, radius)));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|s| s.2).collect()
}

fn hit(p: &Page, lower_body: &str, terms: &[String], radius: usize) -> Hit {
    let chars: Vec<char> = p.body.chars().collect();
    let lower: Vec<char> = lower_body.chars().collect();
    // 小写化可能改变字符数；长度不一致时退回从头截取。
    let at = if lower.len() == chars.len() {
        terms
            .iter()
            .filter_map(|t| find(&lower, &t.chars().collect::<Vec<_>>()))
            .min()
            .unwrap_or(0)
    } else {
        0
    };
    let from = at.saturating_sub(radius);
    let to = (at + radius + 1).min(chars.len());
    let mut summary: String = chars[from..to].iter().collect();
    if from > 0 {
        summary.insert(0, '…');
    }
    if to < chars.len() {
        summary.push('…');
    }
    Hit {
        page: p.id.clone(),
        section: p.section.clone(),
        title: p.title.clone(),
        summary,
    }
}

fn find(hay: &[char], needle: &[char]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}
