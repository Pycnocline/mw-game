//! 任务引导后期玩法验收：读分片，驱动 `tools_quest_guidance_later`。
//! 期望值取自 Issue 说明列（六种类型、可选不拦路、任一/全部前置、任选一与解锁、
//! 队伍共享只发一次、提交台不吞物品、观察台首次工作、一键领取、进度恢复）并手工推导。

mod common;
mod rewards;
mod tasks;

use common::*;
use std::collections::BTreeSet;

#[test]
fn shard_covers_plan_exactly() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let all = read(&format!("shards/{GROUP}/shard.json"));
    let have: BTreeSet<String> = all["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 15);
    assert_eq!(want, have);
    assert_eq!(all["entries"].as_array().unwrap().len(), 15);
}
