//! 只读查询命令：`agent.state`、`agent.inventory`、`agent.blocks`、`agent.find`、`agent.events`。

use crate::session::Session;
use crate::window::OpenWindow;
use mw_play::Mode;
use mw_world::{BlockPos, BlockRegistry};
use serde_json::{json, Value};

/// `agent.blocks` 允许的最大体积。
const MAX_BLOCKS_VOLUME: i64 = 4096;
/// `agent.find` 最多返回的结果数。
const MAX_FIND_RESULTS: usize = 32;

/// 构造 `agent.state` 应答（不含 `ok` 字段，方便 `agent.act` 复用为摘要）。
pub fn state_json(s: &Session) -> Value {
    let p = s.game.player();
    let body = &p.body;
    let vitals = s.game.vitals_view();
    let hunger = s.game.hunger_view();
    let env = s.game.environment_view();
    let held = s.inv.held().map(|st| {
        let key = s.items.get(st.item).key.clone();
        json!({
            "slot": s.inv.selected,
            "item": key,
            "count": st.count,
        })
    });
    let target = s.last_out.as_ref().and_then(|o| o.target).map(|h| {
        let bp = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
        let block = s.block_name(bp).unwrap_or_default();
        json!({
            "pos": [h.cell.x, h.cell.y, h.cell.z],
            "face": face_name(h.normal.to_array()),
            "block": block,
        })
    });
    let eye = body.eye().as_vec3().to_array();
    let dir = p.look.direction().to_array();
    let target_actor = s.game.hit_actor(eye, dir, p.cfg.reach).map(|a| {
        json!({
            "id": a.id,
            "kind": a.kind_name,
            "distance": a.distance,
        })
    });
    let screen = s.window.as_ref().map_or("playing", OpenWindow::screen_name);
    let mode = match s.mode {
        Mode::Survival => "survival",
        Mode::Creative => "creative",
    };
    json!({
        "mode": mode,
        "screen": screen,
        "player": {
            "pos": [body.pos.x, body.pos.y, body.pos.z],
            "vel": [body.vel.x, body.vel.y, body.vel.z],
            "yaw": p.look.yaw,
            "pitch": p.look.pitch,
            "health": vitals.health,
            "max_health": vitals.max_health,
            "hunger": hunger.bar,
            "max_hunger": hunger.max,
            "saturation": hunger.saturation,
            "eating": hunger.eating,
            "hunger_shaking": hunger.shaking,
            "oxygen": vitals.air_ms,
            "max_oxygen": vitals.max_air_ms,
            "burning": vitals.burning,
            "dead": vitals.dead,
            "on_ground": body.on_ground,
            "flying": body.flying,
            "sprinting": body.sprinting,
            "crouching": body.crouching,
            "in_liquid": body.in_liquid,
            "head_in_liquid": body.head_in_liquid,
            "head_in_lava": body.head_in_lava,
            "dimension": s.game.active_dimension_slug(),
        },
        "held": held.unwrap_or_else(|| json!({"slot": s.inv.selected, "item": Value::Null, "count": 0})),
        "target": target,
        "target_actor": target_actor,
        "game_time_ms": s.game.clock_ms(),
        "day_time": env.phase_ms,
        "weather": env.weather,
    })
}

/// 处理 `agent.state`。
pub fn state(s: &Session) -> Value {
    let mut v = state_json(s);
    v["ok"] = json!(true);
    v
}

/// 处理 `agent.inventory`。
pub fn inventory(s: &Session) -> Value {
    let pack = |inv: &mw_items::Inventory| -> Vec<Value> {
        inv.slots()
            .iter()
            .enumerate()
            .filter_map(|(idx, st)| {
                let st = st.as_ref()?;
                Some(json!({
                    "slot": idx,
                    "item": s.items.get(st.item).key.clone(),
                    "count": st.count,
                }))
            })
            .collect()
    };
    json!({
        "ok": true,
        "hotbar_index": s.inv.selected,
        "cursor": s.inv.cursor.0.map(|st| json!({
            "item": s.items.get(st.item).key.clone(),
            "count": st.count,
        })),
        "slots": pack(&s.inv.inv),
        "offhand": pack(&s.inv.off),
        "trinkets": pack(&s.inv.trinkets),
        "back": pack(&s.inv.back),
        "upgrades": pack(&s.inv.upgrades),
    })
}

/// 处理 `agent.blocks`。
pub fn blocks(s: &Session, req: &Value) -> Value {
    let (min, max) = if let (Some(c), Some(r)) = (req.get("center"), req.get("radius")) {
        let Some(c) = parse_i32_3(c) else {
            return err("center 必须是 3 个整数 [x,y,z]");
        };
        let Some(r) = r.as_i64() else {
            return err("radius 必须是整数");
        };
        if !(0..=8).contains(&r) {
            return err("radius 必须在 0..=8 范围内");
        }
        let r = r as i32;
        (
            [c[0] - r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] + r, c[2] + r],
        )
    } else if let (Some(lo), Some(hi)) = (req.get("min"), req.get("max")) {
        let (Some(lo), Some(hi)) = (parse_i32_3(lo), parse_i32_3(hi)) else {
            return err("min 和 max 必须是 3 个整数 [x,y,z]");
        };
        if lo[0] > hi[0] || lo[1] > hi[1] || lo[2] > hi[2] {
            return err("min 的每个分量都必须小于等于 max");
        }
        (lo, hi)
    } else {
        return err("需要提供 min/max 或 center/radius");
    };
    let dx = i64::from(max[0] - min[0]) + 1;
    let dy = i64::from(max[1] - min[1]) + 1;
    let dz = i64::from(max[2] - min[2]) + 1;
    let vol = dx.saturating_mul(dy).saturating_mul(dz);
    if vol > MAX_BLOCKS_VOLUME {
        return err(&format!("查询体积 {vol} 超过上限 {MAX_BLOCKS_VOLUME}"));
    }
    let reg = s.game.registry();
    let mut found = Vec::new();
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                let p = BlockPos::new(x, y, z);
                let Some(id) = s.game.block(p) else {
                    continue;
                };
                let Some(def) = reg.def(id) else {
                    continue;
                };
                if def.name == "base:air" || def.name == "air" {
                    continue;
                }
                found.push(json!({"pos": [x, y, z], "block": def.name}));
            }
        }
    }
    json!({"ok": true, "blocks": found})
}

/// 处理 `agent.find`。
pub fn find(s: &Session, req: &Value) -> Value {
    let Some(name) = req.get("block").and_then(Value::as_str) else {
        return err("缺少 block 字符串参数");
    };
    let radius = req.get("radius").and_then(Value::as_i64).unwrap_or(16);
    if !(1..=64).contains(&radius) {
        return err("radius 必须在 1..=64 范围内");
    }
    let reg = s.game.registry();
    let target = reg.lookup(name).or_else(|| {
        (!name.contains(':'))
            .then(|| reg.lookup(&format!("base:{name}")))
            .flatten()
    });
    let Some(target) = target else {
        return err(&format!("未知方块：{name}"));
    };
    let foot = s.game.player().body.pos;
    let cx = foot.x.floor() as i32;
    let cy = foot.y.floor() as i32;
    let cz = foot.z.floor() as i32;
    let r = radius as i32;
    let r2 = i64::from(r) * i64::from(r);
    let mut hits: Vec<(i64, [i32; 3])> = Vec::new();
    for x in (cx - r)..=(cx + r) {
        for z in (cz - r)..=(cz + r) {
            let dx = i64::from(x - cx);
            let dz = i64::from(z - cz);
            if dx * dx + dz * dz > r2 {
                continue;
            }
            for y in (cy - r)..=(cy + r) {
                let dy = i64::from(y - cy);
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > r2 {
                    continue;
                }
                if s.game.block(BlockPos::new(x, y, z)) == Some(target) {
                    hits.push((d2, [x, y, z]));
                }
            }
        }
    }
    hits.sort_by_key(|&(d2, p)| (d2, p));
    hits.truncate(MAX_FIND_RESULTS);
    let positions: Vec<Value> = hits.into_iter().map(|(_, p)| json!(p)).collect();
    json!({"ok": true, "block": name, "positions": positions})
}

/// 处理 `agent.events`。
pub fn events(s: &Session, req: &Value) -> Value {
    let since = req.get("since").and_then(Value::as_u64).unwrap_or(0);
    let list: Vec<Value> = s
        .events
        .since(since)
        .into_iter()
        .map(|e| e.to_json())
        .collect();
    json!({
        "ok": true,
        "last_seq": s.events.last_seq(),
        "dropped": s.events.dropped(),
        "events": list,
    })
}

/// 解析 `[i32; 3]` JSON 数组。
pub fn parse_i32_3(v: &Value) -> Option<[i32; 3]> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([
        a[0].as_i64()?.try_into().ok()?,
        a[1].as_i64()?.try_into().ok()?,
        a[2].as_i64()?.try_into().ok()?,
    ])
}

/// 构造统一错误应答。
pub fn err(msg: &str) -> Value {
    json!({"ok": false, "error": msg})
}

fn face_name(n: [i32; 3]) -> &'static str {
    match n {
        [1, 0, 0] => "+x",
        [-1, 0, 0] => "-x",
        [0, 1, 0] => "+y",
        [0, -1, 0] => "-y",
        [0, 0, 1] => "+z",
        [0, 0, -1] => "-z",
        _ => "unknown",
    }
}
