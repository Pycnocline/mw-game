//! 本目录各集成测试共用的辅助函数。每个测试只用其中几项。
#![allow(dead_code, unused_imports)]

use mw_logistics::belt::Line;
use mw_logistics::belt::LineState;
use mw_logistics::belt::Segment;
use mw_logistics::client::ItemLink;
use mw_logistics::client::Shared;
use mw_logistics::links::LinkSet;
use mw_logistics::logistics_drawers::Drawer;
use mw_logistics::logistics_drawers::DrawerError;
use mw_logistics::pump::Drive;
use mw_logistics::pump::Pump;
use mw_logistics::store::Chest;
use mw_logistics::store::ItemStore;
use mw_logistics::store::Tank;
use mw_logistics::Blocked;
use mw_logistics::Stack;
use mw_power::PowerClient;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::RwLock;

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
pub fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 共用辅助：`entry_text`。
pub fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

/// 共用辅助：`plan_ids`。
pub fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 共用辅助：`data_path`。
pub fn data_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// 共用辅助：`data`。
pub fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

/// 共用辅助：`quoted`。
pub fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 共用辅助：`plan_ids_2`。
pub fn plan_ids_2(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

/// 共用辅助：`entry_line`。
pub fn entry_line(text: &str, id: &str) -> String {
    text.lines()
        .find(|l| l.contains(&format!("\"id\": \"{id}\"")))
        .unwrap()
        .to_owned()
}

/// 共用辅助：`link`。
pub fn link(src: &Shared<Chest>, dst: &Shared<Chest>, segments: &[Segment]) -> ItemLink {
    ItemLink {
        line: Line::new(segments.to_vec()),
        pump: None,
        motor: None,
        src: src.clone(),
        dst: dst.clone(),
    }
}
