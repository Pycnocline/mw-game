//! 确定性寻路行走：`agent.goto {pos}`，用 A* 在已载入方块上规划路径并按固定步长 0.05 秒行走。
//!
//! 说明：`mw-autoplay::bot::Bot` 含私有字段，无法直接从已加载的试玩或自定义 `VoxelGame` 构造，
//! 因此这里复用相同的固定步长 `FrameInput` 行走机制实现轻量级确定性寻路。

use crate::input::aim_at;
use crate::query::{err, parse_i32_3, state_json};
use crate::session::{Session, DT};
use glam::DVec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// A* 最多展开的节点数。
const MAX_NODES: usize = 8000;
/// 每段最多走多少步（每步 0.05 秒，60 步即 3 秒）。
const MAX_SEG_STEPS: u32 = 60;
/// 总行走步数上限（400 步即 20 秒）。
const MAX_TOTAL_STEPS: u32 = 400;

/// 处理 `agent.goto`。
pub fn handle(s: &mut Session, req: &Value) -> Value {
    let Some(pos) = req.get("pos").and_then(parse_i32_3) else {
        return err("需要提供 pos:[x,y,z]");
    };
    let goal = BlockPos::new(pos[0], pos[1], pos[2]);
    let start = feet_cell(s);
    let since_seq = s.events.last_seq();
    let mut total_steps = 0u32;
    if start != goal {
        let Some(path) = find_path(s, start, goal) else {
            return err(&format!(
                "找不到通往 ({}, {}, {}) 的路径",
                goal.x, goal.y, goal.z
            ));
        };
        for next in path {
            if total_steps >= MAX_TOTAL_STEPS {
                return err("行走超过步数上限，尚未到达目标");
            }
            let target = DVec3::new(
                f64::from(next.x) + 0.5,
                f64::from(next.y),
                f64::from(next.z) + 0.5,
            );
            for _ in 0..MAX_SEG_STEPS {
                if total_steps >= MAX_TOTAL_STEPS {
                    break;
                }
                let p = s.game.player().body.pos;
                let dx = target.x - p.x;
                let dz = target.z - p.z;
                let dist = (dx * dx + dz * dz).sqrt();
                let dy = target.y - p.y;
                if dist < 0.35 && dy.abs() < 0.6 {
                    break;
                }
                let eye = f64::from(s.game.player().body.eye_height);
                let look = DVec3::new(target.x, p.y + eye, target.z);
                aim_at(s, look);
                let mut inp = FrameInput::default();
                inp.movement.forward = 1.0;
                inp.movement.jump = next.y > feet_cell(s).y || dy > 0.25;
                s.step(&inp);
                total_steps += 1;
            }
        }
    }
    let final_cell = feet_cell(s);
    let arrived = (final_cell.x - goal.x).abs() <= 1
        && (final_cell.z - goal.z).abs() <= 1
        && (final_cell.y - goal.y).abs() <= 1;
    let events: Vec<Value> = s
        .events
        .since(since_seq)
        .into_iter()
        .map(|e| e.to_json())
        .collect();
    json!({
        "ok": true,
        "arrived": arrived,
        "steps": total_steps,
        "state": state_json(s),
        "events": events,
    })
}

fn feet_cell(s: &Session) -> BlockPos {
    let p = s.game.player().body.pos;
    BlockPos::new(
        p.x.floor() as i32,
        (p.y + 0.05).floor() as i32,
        p.z.floor() as i32,
    )
}

fn is_solid(s: &Session, p: BlockPos) -> bool {
    s.game
        .block(p)
        .is_some_and(|b| s.game.registry().is_solid(b))
}

fn is_open(s: &Session, p: BlockPos) -> bool {
    s.game
        .block(p)
        .is_some_and(|b| !s.game.registry().is_solid(b))
}

fn can_stand(s: &Session, p: BlockPos) -> bool {
    is_solid(s, p.offset([0, -1, 0])) && is_open(s, p) && is_open(s, p.offset([0, 1, 0]))
}

type Key = (i32, i32, i32);

fn find_path(s: &Session, start: BlockPos, goal: BlockPos) -> Option<Vec<BlockPos>> {
    let key = |p: BlockPos| (p.x, p.y, p.z);
    let h = |p: BlockPos| (p.x - goal.x).abs() + (p.y - goal.y).abs() + (p.z - goal.z).abs();
    let mut best: HashMap<Key, (i32, Option<Key>)> = HashMap::new();
    let mut heap = BinaryHeap::new();
    let mut seen = HashSet::new();
    best.insert(key(start), (0, None));
    heap.push(Reverse((h(start), key(start))));
    let dirs = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    while let Some(Reverse((_, cur))) = heap.pop() {
        if !seen.insert(cur) {
            continue;
        }
        let cp = BlockPos::new(cur.0, cur.1, cur.2);
        if cp == goal {
            let mut path = Vec::new();
            let mut at = cur;
            while let Some(prev) = best[&at].1 {
                path.push(BlockPos::new(at.0, at.1, at.2));
                at = prev;
            }
            path.reverse();
            return Some(path);
        }
        if seen.len() >= MAX_NODES {
            return None;
        }
        let g = best[&cur].0;
        for [dx, dz] in dirs {
            for dy in [0, 1, -1, -2] {
                let np = cp.offset([dx, dy, dz]);
                if dy == 1 && !is_open(s, cp.offset([0, 2, 0])) {
                    continue;
                }
                if !can_stand(s, np) {
                    continue;
                }
                let nk = key(np);
                let ng = g + 1 + dy.abs();
                if best.get(&nk).is_none_or(|b| ng < b.0) {
                    best.insert(nk, (ng, Some(cur)));
                    heap.push(Reverse((ng + h(np), nk)));
                }
            }
        }
    }
    let _ = DT;
    None
}
