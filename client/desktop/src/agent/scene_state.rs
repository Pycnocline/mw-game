//! 桌面端代理状态与背包扩展字段、`FxEvent` 采集及 `agent.set_blocks` 参数解析。

use crate::agent;
use crate::gameui::GameUi;
use mw_play::{FxEvent, VoxelGame};
use serde_json::{json, Value};

/// `agent.set_blocks` 单次允许写入的最大方块数。
pub const MAX_SET_BLOCKS: usize = 512;

pub(super) fn as_i32_3(v: &Value) -> Option<[i32; 3]> {
    let a = v.as_array().filter(|a| a.len() == 3)?;
    Some([
        a[0].as_i64()?.try_into().ok()?,
        a[1].as_i64()?.try_into().ok()?,
        a[2].as_i64()?.try_into().ok()?,
    ])
}

/// 组装 `agent.state` 中扩展的玩家状态与准星生物字段。
pub fn append_extra_state(
    obj: &mut serde_json::Map<String, Value>,
    game: &VoxelGame,
    online: bool,
    particles: usize,
) {
    let p = game.player();
    let body = &p.body;
    let vitals = game.vitals_view();
    let hunger = game.hunger_view();
    if let Some(player) = obj.get_mut("player").and_then(Value::as_object_mut) {
        player.insert("vel".into(), json!([body.vel.x, body.vel.y, body.vel.z]));
        player.insert("max_oxygen".into(), json!(vitals.max_air_ms));
        player.insert("burning".into(), json!(vitals.burning));
        player.insert("dead".into(), json!(vitals.dead));
        player.insert("max_hunger".into(), json!(hunger.max));
        player.insert("saturation".into(), json!(hunger.saturation));
        player.insert("eating".into(), json!(hunger.eating));
        player.insert("hunger_shaking".into(), json!(hunger.shaking));
        player.insert("in_liquid".into(), json!(body.in_liquid));
        player.insert("head_in_liquid".into(), json!(body.head_in_liquid));
        player.insert("head_in_lava".into(), json!(body.head_in_lava));
        player.insert("sprinting".into(), json!(body.sprinting));
        player.insert("crouching".into(), json!(body.crouching));
    }
    let eye = (body.pos.as_vec3() + glam::Vec3::Y * body.eye_height).to_array();
    let dir = p.look.direction().to_array();
    let target_actor = game.hit_actor(eye, dir, p.cfg.reach).map(|a| {
        json!({
            "id": a.id,
            "kind": a.kind_name,
            "distance": a.distance,
        })
    });
    obj.insert("target_actor".into(), target_actor.unwrap_or(Value::Null));
    obj.insert("online".into(), json!(online));
    obj.insert("particles".into(), json!(particles));
}

/// 组装 `agent.inventory` 中的副手、饰品、背部、升级槽与光标。
pub fn append_extra_inv(obj: &mut serde_json::Map<String, Value>, ui: &GameUi) {
    let inv = ui.player();
    let pack = |bag: &mw_items::Inventory| -> Vec<Value> {
        bag.slots()
            .iter()
            .enumerate()
            .filter_map(|(slot, st)| {
                let st = st.as_ref()?;
                Some(json!({
                    "slot": slot,
                    "item": ui.items().get(st.item).key,
                    "count": st.count,
                }))
            })
            .collect()
    };
    let cursor = inv.cursor.0.map(|st| {
        json!({
            "item": ui.items().get(st.item).key,
            "count": st.count,
        })
    });
    obj.insert("cursor".into(), cursor.unwrap_or(Value::Null));
    obj.insert("offhand".into(), json!(pack(&inv.off)));
    obj.insert("trinkets".into(), json!(pack(&inv.trinkets)));
    obj.insert("back".into(), json!(pack(&inv.back)));
    obj.insert("upgrades".into(), json!(pack(&inv.upgrades)));
}

/// 记录离散表现事件到代理事件缓冲（供粒子/音效触发断言）。
pub fn record_fx_events(t_ms: u64, events: &[FxEvent]) {
    if !agent::active() {
        return;
    }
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
        agent::record_event(t_ms, "fx", text);
    }
}

pub(crate) fn parse_block_entries(req: &Value) -> Result<Vec<([i32; 3], String)>, String> {
    if let Some(arr) = req.get("blocks").and_then(Value::as_array) {
        if arr.len() > MAX_SET_BLOCKS {
            return Err(format!(
                "blocks 数量 {} 超过上限 {MAX_SET_BLOCKS}",
                arr.len()
            ));
        }
        return arr
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let pos = item
                    .get("pos")
                    .and_then(as_i32_3)
                    .ok_or_else(|| format!("blocks[{i}].pos 必须是 3 个整数"))?;
                let block = item
                    .get("block")
                    .and_then(Value::as_str)
                    .filter(|b| !b.is_empty())
                    .ok_or_else(|| format!("blocks[{i}].block 必须是非空字符串"))?;
                Ok((pos, block.to_owned()))
            })
            .collect();
    }
    let min = req
        .get("min")
        .and_then(as_i32_3)
        .ok_or("需要提供 blocks 列表或 min/max/block")?;
    let max = req
        .get("max")
        .and_then(as_i32_3)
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
