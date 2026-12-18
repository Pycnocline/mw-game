use crate::{Component, DataError, PageMeta};
use std::collections::BTreeMap;

fn invalid() -> DataError {
    DataError("无效指南页头".into())
}

fn scalar(value: &str) -> Result<&str, DataError> {
    let mut v = value.trim();
    for quote in ['"', '\''] {
        if v.starts_with(quote) {
            v = v[1..].strip_suffix(quote).ok_or_else(invalid)?.trim();
            break;
        }
    }
    if v.is_empty() {
        return Err(invalid());
    }
    Ok(v)
}

fn list(raw: &str) -> Result<Vec<String>, DataError> {
    let v = raw.trim();
    let values = match v.strip_prefix('[') {
        Some(s) => s.strip_suffix(']').ok_or_else(invalid)?.trim(),
        None if v.ends_with(']') => return Err(invalid()),
        None => v,
    };
    if values.is_empty() {
        return Ok(Vec::new());
    }
    values
        .split(',')
        .map(|s| scalar(s).map(str::to_owned))
        .collect()
}

/// 元数据为四个键值，列表使用逗号分隔（可带方括号）或逐行以短横线开头。
pub fn parse_page(text: &str) -> Result<(PageMeta, Vec<Component>), DataError> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Err(invalid());
    }
    let mut fields = BTreeMap::new();
    let mut current = None;
    loop {
        let line = lines.next().ok_or_else(invalid)?.trim();
        if line == "---" {
            break;
        }
        if line.is_empty() {
            continue;
        }
        if let Some(v) = line.strip_prefix("- ") {
            let key = current.ok_or_else(invalid)?;
            let list: &mut String = fields.get_mut(key).ok_or_else(invalid)?;
            if !list.is_empty() {
                list.push(',');
            }
            list.push_str(v);
            continue;
        }
        let (name, raw) = line.split_once(':').ok_or_else(invalid)?;
        let key = name.trim();
        let v = raw.trim();
        if !matches!(key, "id" | "title" | "items" | "mechanisms")
            || fields.insert(key, v.to_owned()).is_some()
        {
            return Err(invalid());
        }
        current = (matches!(key, "items" | "mechanisms") && v.is_empty()).then_some(key);
    }
    let field = |key| fields.get(key).map(String::as_str).ok_or_else(invalid);
    let meta = PageMeta {
        id: scalar(field("id")?)?.into(),
        title: scalar(field("title")?)?.into(),
        items: list(field("items")?)?,
        mechanisms: list(field("mechanisms")?)?,
    };
    let mut parts = Vec::new();
    for line in lines {
        let mut rest = line;
        while let Some((_, tail)) = rest.split_once("{{") {
            let malformed = || DataError(format!("指南页 {} 中的无效组件 {tail}", meta.id));
            let (token, after) = tail.split_once("}}").ok_or_else(malformed)?;
            let (kind, raw) = token.split_once(':').ok_or_else(malformed)?;
            let id = raw.trim();
            if id.is_empty() || id.contains(['{', '}']) {
                return Err(malformed());
            }
            parts.push(match kind.trim() {
                "item" => Component::Item(id.into()),
                "recipe" => Component::Recipe(id.into()),
                "structure" => Component::Structure(id.into()),
                "order" | "order_example" | "order-example" => Component::OrderExample(id.into()),
                _ => return Err(malformed()),
            });
            rest = after;
        }
    }
    Ok((meta, parts))
}
