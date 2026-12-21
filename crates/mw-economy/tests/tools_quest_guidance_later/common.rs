//! 共用读取与构造函数。

use mw_economy::tools_quest_guidance_later::*;
use mw_economy::Reward;
use serde_json::Value;

pub const GROUP: &str = "tools-quest-guidance-later";

pub fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

pub fn task(id: &str, goal: LaterGoal) -> LaterTask {
    LaterTask {
        id: id.into(),
        goal,
        optional: false,
        prereq: None,
        reward: LaterReward::Plain(Reward::Coins(1)),
        share: ShareMode::Once,
    }
}

pub fn pre(mode: PrereqMode, ids: &[&str]) -> Option<Prereq> {
    Some(Prereq {
        mode,
        ids: ids.iter().map(|s| s.to_string()).collect(),
    })
}

pub fn killed(m: &str) -> LaterEvent {
    LaterEvent::Killed(m.into())
}
