//! 游戏状态查询与结构化 `Action` 转换（只依赖 `mw-play`/`mw-world`/`mw-ui` 数据接口）。

use super::parse::{BlocksReq, FindReq, MAX_FIND_RESULTS};
use crate::{gameui::GameUi, overlay::Overlay, survival::Mode};
use mw_play::{Action, ContainerOp, InvOp, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};
use serde_json::{json, Value};

/// 将当前 `mw_ui::Screen` 映射为稳定的窗口标识。
pub fn screen_name(ui: &GameUi, overlay: &Overlay) -> &'static str {
    use mw_ui::Screen;
    if overlay.chat.is_open() {
        return "chat";
    }
    if overlay.map.open {
        return "map";
    }
    match &ui.ui.screen {
        Screen::Hud => "playing",
        Screen::Menu(_) => "paused",
        Screen::Inventory(_) => "inventory",
        Screen::Creative(_) => "creative",
        Screen::Machine(_) => "machine",
        Screen::Recipes(_) => "recipes",
        Screen::Label(_) => "label",
        Screen::External => "external",
        Screen::List(_) => "list",
        Screen::Form(_) => "form",
        Screen::Route(_) => "route",
        Screen::Frequency(_) => "frequency",
        Screen::Tank(_) => "tank",
        Screen::Site(_) => "site",
        Screen::Disposal(_) => "disposal",
        Screen::Casting(_) => "casting",
        Screen::Vault(_) => "vault",
        Screen::Drive(_) => "drive",
        Screen::Cabinet(_) => "cabinet",
        Screen::Pattern(_) => "pattern",
        Screen::Providers(_) => "providers",
        Screen::Order(_) => "order",
        Screen::Quick(_) => "quick",
    }
}

/// 组装 `agent.state` 应答 JSON（在游戏局内调用）。
pub fn state_json(game: &VoxelGame, ui: &GameUi, overlay: &Overlay) -> Value {
    let player = game.player();
    let body = &player.body;
    let inv = ui.player();
    let held = inv.held().map(|s| {
        json!({
            "slot": inv.selected,
            "item": ui.items().get(s.item).key,
            "count": s.count,
        })
    });
    let mode = if ui.mode() == Mode::Creative {
        "creative"
    } else {
        "survival"
    };
    let vitals = game.vitals_view();
    let hunger = game.hunger_view();
    let env = game.environment_view();
    let target = raycast_target(game);
    json!({
        "ok": true,
        "mode": mode,
        "screen": screen_name(ui, overlay),
        "player": {
            "pos": [body.pos.x, body.pos.y, body.pos.z],
            "yaw": player.look.yaw,
            "pitch": player.look.pitch,
            "health": vitals.health,
            "max_health": vitals.max_health,
            "hunger": hunger.bar,
            "oxygen": vitals.air_ms,
            "on_ground": body.on_ground,
            "flying": body.flying,
            "dimension": game.active_dimension_slug(),
        },
        "held": held.unwrap_or_else(|| json!({"slot": inv.selected, "item": null, "count": 0})),
        "target": target,
        "game_time_ms": game.global_time_ms(),
        "day_time": env.phase_ms,
        "weather": game.weather_id(),
    })
}

fn raycast_target(game: &VoxelGame) -> Value {
    let p = game.player();
    let eye = p.body.pos + glam::DVec3::Y * f64::from(p.body.eye_height);
    let dir = p.look.direction();
    let reach = 6.0_f32;
    let step = 0.05_f32;
    let mut prev = eye.floor().as_ivec3();
    let mut d = 0.0_f32;
    while d <= reach {
        let cur = (eye + (dir * d).as_dvec3()).floor().as_ivec3();
        if cur != prev {
            let bp = BlockPos::new(cur.x, cur.y, cur.z);
            if let Some(id) = game.block(bp) {
                if id.0 != 0 {
                    let block = game
                        .registry()
                        .def(id)
                        .map(|def| def.name.clone())
                        .unwrap_or_default();
                    let face = prev - cur;
                    return json!({
                        "pos": [cur.x, cur.y, cur.z],
                        "face": [face.x, face.y, face.z],
                        "block": block,
                    });
                }
            }
            prev = cur;
        }
        d += step;
    }
    Value::Null
}

/// 组装 `agent.inventory` 应答 JSON。
pub fn inventory_json(ui: &GameUi) -> Value {
    let inv = ui.player();
    let mut slots = Vec::new();
    for i in 0..inv.inv.len() {
        if let Some(stack) = inv.inv.get(i) {
            slots.push(json!({
                "slot": i,
                "item": ui.items().get(stack.item).key,
                "count": stack.count,
            }));
        }
    }
    json!({
        "ok": true,
        "hotbar_index": inv.selected,
        "slots": slots,
    })
}

/// 查询区域非空气方块。
pub fn blocks_json(game: &VoxelGame, req: BlocksReq) -> Value {
    let mut blocks = Vec::new();
    for x in req.min[0]..=req.max[0] {
        for y in req.min[1]..=req.max[1] {
            for z in req.min[2]..=req.max[2] {
                let bp = BlockPos::new(x, y, z);
                let Some(id) = game.block(bp) else { continue };
                if id.0 == 0 {
                    continue;
                }
                let name = game
                    .registry()
                    .def(id)
                    .map(|d| d.name.as_str())
                    .unwrap_or("");
                blocks.push(json!({
                    "pos": [x, y, z],
                    "block": name,
                }));
            }
        }
    }
    json!({"ok": true, "blocks": blocks})
}

/// 查找附近指定方块，按距离排序并限制 32 条。
pub fn find_json(game: &VoxelGame, req: &FindReq) -> Value {
    let origin = game.player().body.pos.floor().as_ivec3();
    let target_name = req.block.as_str();
    let r = req.radius;
    let mut found: Vec<(i32, [i32; 3])> = Vec::new();
    for dx in -r..=r {
        for dz in -r..=r {
            for dy in (-r).max(-64)..=r.min(64) {
                let p = [origin.x + dx, origin.y + dy, origin.z + dz];
                let Some(id) = game.block(BlockPos::new(p[0], p[1], p[2])) else {
                    continue;
                };
                if id.0 == 0 {
                    continue;
                }
                let name = game
                    .registry()
                    .def(id)
                    .map(|d| d.name.as_str())
                    .unwrap_or("");
                if name == target_name {
                    found.push((dx * dx + dy * dy + dz * dz, p));
                }
            }
        }
    }
    found.sort_by_key(|(d2, p)| (*d2, *p));
    found.truncate(MAX_FIND_RESULTS);
    let positions: Vec<Value> = found.into_iter().map(|(_, p)| json!(p)).collect();
    json!({"ok": true, "block": req.block, "positions": positions})
}

/// 组装 `agent.window` 应答 JSON。
pub fn window_json(ui: &GameUi, overlay: &Overlay) -> Value {
    let screen = screen_name(ui, overlay);
    json!({
        "ok": true,
        "screen": screen,
        "open": ui.open() || overlay.captures(),
        "typing": ui.typing() || overlay.chat.is_open(),
        "note": "机器/箱子内部槽位细粒度只读导出暂未覆盖，可配合 agent.ui 与 agent.inventory 查看。",
    })
}

/// 把 `agent.action` JSON 转换为 `mw_play::Action`。
pub fn parse_action(req: &Value) -> Result<Action, String> {
    let kind = req
        .get("type")
        .and_then(Value::as_str)
        .ok_or("参数 type 缺失")?;
    let pos3 = || -> Result<[i32; 3], String> {
        let arr = req
            .get("pos")
            .and_then(Value::as_array)
            .ok_or("参数 pos 缺失")?;
        if arr.len() != 3 {
            return Err("参数 pos 长度必须为 3".into());
        }
        Ok([
            arr[0].as_i64().ok_or("pos[0] 非整数")? as i32,
            arr[1].as_i64().ok_or("pos[1] 非整数")? as i32,
            arr[2].as_i64().ok_or("pos[2] 非整数")? as i32,
        ])
    };
    let u = |k: &str, def: u64| req.get(k).and_then(Value::as_u64).unwrap_or(def);
    match kind {
        "break" => Ok(Action::Break {
            pos: pos3()?,
            face: u("face", 0) as u8,
        }),
        "use_block" => Ok(Action::UseBlock {
            pos: pos3()?,
            face: u("face", 0) as u8,
            hand: u("hand", 0) as u8,
            look: u("look", 0) as u8,
        }),
        "pickup" => Ok(Action::Pickup {
            drop_id: req
                .get("drop_id")
                .and_then(Value::as_u64)
                .ok_or("缺少 drop_id")?,
        }),
        "inv" => Ok(Action::Inv(InvOp {
            kind: u("kind", 0) as u8,
            slot: u("slot", 0) as u16,
            slot2: u("slot2", 0) as u16,
            button: u("button", 0) as u8,
        })),
        "container" => Ok(Action::Container {
            pos: pos3()?,
            op: ContainerOp {
                kind: u("kind", 0) as u8,
                slot: u("slot", 0) as u16,
                count: u("count", 1) as u32,
            },
        }),
        "palette" => Ok(Action::Palette {
            item: req.get("item").and_then(Value::as_u64).ok_or("缺少 item")? as u32,
            button: u("button", 0) as u8,
        }),
        "craft" => Ok(Action::Craft {
            dim: u("dim", 2) as u8,
            mode: u("mode", 0) as u8,
        }),
        "throw" => {
            let aim = req
                .get("aim")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 2)
                .map(|a| {
                    [
                        a[0].as_u64().unwrap_or(0) as u16,
                        a[1].as_u64().unwrap_or(0) as u16,
                    ]
                })
                .unwrap_or([0, 0]);
            Ok(Action::Throw {
                from: u("from", 0) as u8,
                count: u("count", 1) as u32,
                aim,
            })
        }
        other => Err(format!("不支持的 action 类型：{other}")),
    }
}
