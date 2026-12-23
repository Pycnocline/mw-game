//! 桌面端代理场景工具：`agent.actors`、`agent.drops`、`agent.spawn_actor`、`agent.set_blocks`、`agent.trials`。

use crate::agent::{self, parse::MAX_FIND_RESULTS};
use crate::gameui::GameUi;
use mw_play::{Residency, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};
use serde_json::{json, Value};

pub use crate::agent::scene_state::{append_extra_inv, append_extra_state, record_fx_events};

const DEFAULT_RADIUS: f32 = 32.0;

fn parse_radius(req: &Value) -> f32 {
    req.get("radius")
        .and_then(Value::as_f64)
        .map(|v| (v as f32).clamp(0.5, 128.0))
        .unwrap_or(DEFAULT_RADIUS)
}

/// 列出半径内的活跃生物与死亡残影。
pub fn actors_json(game: &VoxelGame, req: &Value) -> Value {
    let radius = parse_radius(req);
    let kind_filter = req.get("kind").and_then(Value::as_str);
    let me = game.player().body.pos.as_vec3();
    let alive: Vec<Value> = game
        .actor_instances(1.0)
        .into_iter()
        .filter(|a| kind_filter.is_none_or(|k| a.kind_name == k))
        .filter_map(|a| {
            let d = (glam::Vec3::from(a.pos) - me).length();
            (d <= radius).then(|| {
                json!({
                    "id": a.id, "kind": a.kind_name, "pos": a.pos,
                    "yaw": a.yaw, "distance": d, "hurt": game.actor_hurt(a.id),
                })
            })
        })
        .collect();
    let dying: Vec<Value> = game
        .actor_draws(&[])
        .into_iter()
        .filter(|d| kind_filter.is_none_or(|k| d.actor.kind_name == k))
        .filter_map(|d| {
            let dist = (glam::Vec3::from(d.actor.pos) - me).length();
            (dist <= radius).then(|| {
                json!({
                    "id": d.actor.id, "kind": d.actor.kind_name, "pos": d.actor.pos,
                    "yaw": d.actor.yaw, "roll": d.tip.roll, "sink": d.tip.sink,
                    "shrink": d.tip.shrink, "hurt": d.hurt,
                })
            })
        })
        .collect();
    json!({"ok": true, "actors": alive, "dying": dying})
}

/// 列出半径内的地面掉落物。
pub fn drops_json(game: &VoxelGame, ui: &GameUi, req: &Value) -> Value {
    let radius = parse_radius(req);
    let me = game.player().body.pos.as_vec3();
    let drops: Vec<Value> = game
        .loose_items()
        .filter_map(|d| {
            let dist = (glam::Vec3::from(d.pos) - me).length();
            (dist <= radius).then(|| {
                json!({
                    "id": d.id,
                    "item": ui.items().get(mw_items::ItemId(d.item)).key,
                    "count": d.count,
                    "pos": d.pos,
                    "distance": dist,
                })
            })
        })
        .collect();
    json!({"ok": true, "drops": drops})
}

/// 在单机世界生成一只指定种类的生物。
pub fn spawn_actor_json(game: &mut VoxelGame, online: bool, req: &Value) -> Value {
    if online {
        return agent::err_json("联机模式不允许本地生成生物");
    }
    let Some(kind) = req.get("kind").and_then(Value::as_str) else {
        return agent::err_json("缺少 kind 字符串参数");
    };
    let pos = if let Some(p) = req.get("pos") {
        let Some(a) = p.as_array().filter(|a| a.len() == 3) else {
            return agent::err_json("pos 必须是长度为 3 的数值数组");
        };
        let (Some(x), Some(y), Some(z)) = (a[0].as_f64(), a[1].as_f64(), a[2].as_f64()) else {
            return agent::err_json("pos 分量必须是数字");
        };
        [x as f32, y as f32, z as f32]
    } else {
        let ahead = req
            .get("ahead")
            .and_then(Value::as_f64)
            .unwrap_or(3.0)
            .clamp(0.5, 32.0) as f32;
        let p = game.player();
        let feet = p.body.pos.as_vec3();
        let at = feet + p.look.direction() * ahead;
        [at.x, feet.y, at.z]
    };
    let res = match req.get("residency").and_then(Value::as_str) {
        Some("persistent") => Some(Residency::Persistent),
        Some("ephemeral") => Some(Residency::Ephemeral),
        None => None,
        Some(other) => return agent::err_json(format!("不支持的 residency：{other}")),
    };
    let mm = pos.map(|v| (v * 1_000.0).round() as i32);
    match game.spawn_actor_kind(kind, mm, res) {
        Some(id) => json!({"ok": true, "id": id, "kind": kind, "pos": pos}),
        None => agent::err_json(format!("未知生物种类或无法生成：{kind}")),
    }
}

/// 批量放置方块（单机世界专用，上限 512 格）。
pub fn set_blocks_json(game: &mut VoxelGame, online: bool, req: &Value) -> Value {
    if online {
        return agent::err_json("联机模式不允许本地批量改方块");
    }
    let entries = match crate::agent::scene_state::parse_block_entries(req) {
        Ok(list) => list,
        Err(e) => return agent::err_json(e),
    };
    let (mut placed, mut skipped) = (0usize, 0usize);
    for (pos, name) in entries {
        let full = if name.contains(':') {
            name
        } else {
            format!("base:{name}")
        };
        let Some(id) = game.registry().lookup(&full) else {
            return agent::err_json(format!("未知方块：{full}"));
        };
        if game
            .set_block(BlockPos::new(pos[0], pos[1], pos[2]), id)
            .is_some()
        {
            placed += 1;
        } else {
            skipped += 1;
        }
    }
    let _ = MAX_FIND_RESULTS;
    json!({"ok": true, "placed": placed, "skipped": skipped})
}

/// 列出全部内置功能试玩场景。
pub fn trials_json() -> Value {
    #[cfg(feature = "trials")]
    {
        let mut list = Vec::new();
        for g in mw_trials::GROUPS {
            for t in g.trials {
                let items: Vec<Value> = t
                    .items
                    .iter()
                    .map(|&(k, c)| json!({"item": k, "count": c}))
                    .collect();
                list.push(json!({
                    "group": g.id, "id": t.id, "creative": t.creative,
                    "flying": t.flying, "top_tier": t.top_tier, "items": items,
                }));
            }
        }
        json!({"ok": true, "trials": list})
    }
    #[cfg(not(feature = "trials"))]
    json!({"ok": true, "trials": []})
}
