//! Shared helpers and the mechanism tests of group `industry-misc-later`.

mod boards;
mod grinding;
mod lines;
mod signals;
mod tanks;

use serde_json::Value;

/// Group name.
pub const GROUP: &str = "industry-misc-later";

/// Reads a JSON file under `mw-content/data`.
pub fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// One shard entry by id.
pub fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone()
}
