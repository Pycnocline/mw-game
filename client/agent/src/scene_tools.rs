//! 场景实体与批量搭建工具：`agent.actors`、`agent.drops`、`agent.spawn_actor`、`agent.set_blocks`、`agent.trials`。

use crate::query::{err, parse_i32_3};
use crate::session::Session;
use mw_play::{FxEvent, Residency};
use mw_world::{BlockPos, BlockRegistry};
use serde_json::{json, Value};

/// `agent.set_blocks` 单次允许写入的最大方块数。
pub const MAX_SET_BLOCKS: usize = 512;
/// `agent.actors` 与 `agent.drops` 默认查询半径（格）。
const DEFAULT_RADIUS: f32 = 32.0;

/// 列出半径内的活跃生物与死亡残影。
pub fn actors(s: &Session, req: &Value) -> Value {
    let radius = parse_radius(req, DEFAULT_RADIUS, 128.0);
    let kind_filter = req.get("kind").and_then(Value::as_str);
    let me = s.game.player().body.pos.as_vec3();
    let mut alive = Vec::new();
    for a in s.game.actor_instances(1.0) {
        if let Some(k) = kind_filter {
            if a.kind_name != k {
                continue;
            }
        }
        let d = (glam::Vec3::from(a.pos) - me).length();
        if d > radius {
            continue;
        }
        alive.push(json!({
            "id": a.id,
            "kind": a.kind_name,
            "pos": a.pos,
            "yaw": a.yaw,
            "distance": d,
            "hurt": s.game.actor_hurt(a.id),
        }));
    }
    let mut dying = Vec::new();
    for draw in s.game.actor_draws(&[]) {
        let a = &draw.actor;
        if let Some(k) = kind_filter {
            if a.kind_name != k {
                continue;
            }
        }
        let d = (glam::Vec3::from(a.pos) - me).length();
        if d > radius {
            continue;
        }
        dying.push(json!({
            "id": a.id,
            "kind": a.kind_name,
            "pos": a.pos,
            "yaw": a.yaw,
            "roll": draw.tip.roll,
            "sink": draw.tip.sink,
            "shrink": draw.tip.shrink,
            "hurt": draw.hurt,
        }));
    }
    json!({"ok": true, "actors": alive, "dying": dying})
}

/// 列出半径内的地面掉落物。
pub fn drops(s: &Session, req: &Value) -> Value {
    let radius = parse_radius(req, DEFAULT_RADIUS, 128.0);
    let me = s.game.player().body.pos.as_vec3();
    let mut out = Vec::new();
    for d in s.game.loose_items() {
        let dist = (glam::Vec3::from(d.pos) - me).length();
        if dist > radius {
            continue;
        }
        let item = s.items.get(mw_items::ItemId(d.item)).key.clone();
        out.push(json!({
            "id": d.id,
            "item": item,
            "count": d.count,
            "pos": d.pos,
            "distance": dist,
        }));
    }
    json!({"ok": true, "drops": out})
}

/// 在单机世界里生成一只指定种类的生物。
pub fn spawn_actor(s: &mut Session, req: &Value) -> Value {
    let Some(kind) = req.get("kind").and_then(Value::as_str) else {
        return err("缺少 kind 字符串参数");
    };
    let pos = if let Some(p) = req.get("pos") {
        let Some(a) = p.as_array().filter(|a| a.len() == 3) else {
            return err("pos 必须是长度为 3 的数值数组");
        };
        let (Some(x), Some(y), Some(z)) = (a[0].as_f64(), a[1].as_f64(), a[2].as_f64()) else {
            return err("pos 分量必须是数字");
        };
        [x as f32, y as f32, z as f32]
    } else {
        let ahead = req
            .get("ahead")
            .and_then(Value::as_f64)
            .unwrap_or(3.0)
            .clamp(0.5, 32.0) as f32;
        let p = s.game.player();
        let feet = p.body.pos.as_vec3();
        let at = feet + p.look.direction() * ahead;
        [at.x, feet.y, at.z]
    };
    let res = match req.get("residency").and_then(Value::as_str) {
        Some("persistent") => Some(Residency::Persistent),
        Some("ephemeral") => Some(Residency::Ephemeral),
        None => None,
        Some(other) => return err(&format!("不支持的 residency：{other}")),
    };
    let mm = pos.map(|v| (v * 1_000.0).round() as i32);
    match s.game.spawn_actor_kind(kind, mm, res) {
        Some(id) => json!({"ok": true, "id": id, "kind": kind, "pos": pos}),
        None => err(&format!("未知生物种类或无法生成：{kind}")),
    }
}

/// 批量放置方块（区域填充或显式列表），上限 512 格。
pub fn set_blocks(s: &mut Session, req: &Value) -> Value {
    let entries = match parse_block_entries(req) {
        Ok(list) => list,
        Err(e) => return err(&e),
    };
    let mut placed = 0usize;
    let mut skipped = 0usize;
    for (pos, name) in entries {
        let full = if name.contains(':') {
            name
        } else {
            format!("base:{name}")
        };
        let Some(id) = s.game.registry().lookup(&full) else {
            return err(&format!("未知方块：{full}"));
        };
        if s.game
            .set_block(BlockPos::new(pos[0], pos[1], pos[2]), id)
            .is_some()
        {
            placed += 1;
        } else {
            skipped += 1;
        }
    }
    json!({"ok": true, "placed": placed, "skipped": skipped})
}

/// 列出全部内置功能试玩场景。
pub fn trials() -> Value {
    let mut list = Vec::new();
    for g in mw_trials::GROUPS {
        for t in g.trials {
            let items: Vec<Value> = t
                .items
                .iter()
                .map(|&(k, c)| json!({"item": k, "count": c}))
                .collect();
            list.push(json!({
                "group": g.id,
                "id": t.id,
                "creative": t.creative,
                "flying": t.flying,
                "top_tier": t.top_tier,
                "items": items,
            }));
        }
    }
    json!({"ok": true, "trials": list})
}

/// 把一帧表现事件精简写入事件日志（离散事件全记，连续事件仅记摘要）。
pub fn record_fx_events(s: &mut Session, events: &[FxEvent]) {
    let t_ms = s.game.clock_ms();
    for ev in events {
        let text = match ev {
            FxEvent::BlockBreak { name, at, .. } => format!("block_break {name} @{at:?}"),
            FxEvent::BlockPlace { name, at, .. } => format!("block_place {name} @{at:?}"),
            FxEvent::Boom { boom } => format!("boom charges={} @{:?}", boom.charges, boom.at),
            FxEvent::WaterEnter { speed, .. } => format!("water_enter speed={speed:.2}"),
            FxEvent::WaterExit { .. } => "water_exit".to_owned(),
            FxEvent::EatFinish { item_key, .. } => format!("eat_finish {item_key}"),
            FxEvent::Hurt { .. } => "hurt".to_owned(),
            FxEvent::Death { .. } => "death".to_owned(),
            FxEvent::ActorHit { at } => format!("actor_hit @{at:?}"),
            FxEvent::ActorDeath { at } => format!("actor_death @{at:?}"),
            FxEvent::DigProgress { .. }
            | FxEvent::UnderwaterBubble { .. }
            | FxEvent::EatingCrumb { .. } => continue,
        };
        s.events.push(t_ms, "fx", text);
    }
}

fn parse_radius(req: &Value, default: f32, max: f32) -> f32 {
    req.get("radius")
        .and_then(Value::as_f64)
        .map(|v| (v as f32).clamp(0.5, max))
        .unwrap_or(default)
}

fn parse_block_entries(req: &Value) -> Result<Vec<([i32; 3], String)>, String> {
    if let Some(arr) = req.get("blocks").and_then(Value::as_array) {
        if arr.len() > MAX_SET_BLOCKS {
            return Err(format!(
                "blocks 数量 {} 超过上限 {MAX_SET_BLOCKS}",
                arr.len()
            ));
        }
        let mut out = Vec::with_capacity(arr.len());
        for (i, item) in arr.iter().enumerate() {
            let pos = item
                .get("pos")
                .and_then(parse_i32_3)
                .ok_or_else(|| format!("blocks[{i}].pos 必须是 3 个整数"))?;
            let block = item
                .get("block")
                .and_then(Value::as_str)
                .filter(|b| !b.is_empty())
                .ok_or_else(|| format!("blocks[{i}].block 必须是非空字符串"))?;
            out.push((pos, block.to_owned()));
        }
        return Ok(out);
    }
    let min = req
        .get("min")
        .and_then(parse_i32_3)
        .ok_or("需要提供 blocks 列表或 min/max/block")?;
    let max = req
        .get("max")
        .and_then(parse_i32_3)
        .ok_or("需要提供 blocks 列表或 min/max/block")?;
    let block = req
        .get("block")
        .and_then(Value::as_str)
        .filter(|b| !b.is_empty())
        .ok_or("缺少 block 字符串参数")?;
    if min[0] > max[0] || min[1] > max[1] || min[2] > max[2] {
        return Err("min 不能大于 max".into());
    }
    let vol = (i64::from(max[0] - min[0]) + 1)
        * (i64::from(max[1] - min[1]) + 1)
        * (i64::from(max[2] - min[2]) + 1);
    if vol > MAX_SET_BLOCKS as i64 {
        return Err(format!("填充体积 {vol} 超过上限 {MAX_SET_BLOCKS}"));
    }
    let mut out = Vec::with_capacity(vol as usize);
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                out.push(([x, y, z], block.to_owned()));
            }
        }
    }
    Ok(out)
}
