//! 三个后期世界组测试共用：不引入 JSON 依赖，按文本读分片与预期清单。
#![allow(dead_code)]
use std::collections::BTreeSet;

fn path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 分片里每个条目标识（`"id": "..."`）。
pub fn shard_ids(group: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path(&format!("shards/{group}/shard.json"))).unwrap();
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里该组数组内的全部标识。
pub fn plan_ids(group: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path("shard-plan.json")).unwrap();
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

/// 某条目到下一个条目之间的原文，用于核对字段。
pub fn entry_text(group: &str, id: &str) -> String {
    let text = std::fs::read_to_string(path(&format!("shards/{group}/shard.json"))).unwrap();
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

/// 分片里 `"kind": "<kind>"` 的条目数。
pub fn kind_count(group: &str, kind: &str) -> usize {
    std::fs::read_to_string(path(&format!("shards/{group}/shard.json")))
        .unwrap()
        .matches(&format!("\"kind\": \"{kind}\""))
        .count()
}

/// README 是否存在。
pub fn has_readme(group: &str) -> bool {
    std::path::Path::new(&path(&format!("shards/{group}/README.md"))).is_file()
}
