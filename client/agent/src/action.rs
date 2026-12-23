//! 结构化动作命令：`agent.action`，经 `VoxelGame::queue_action` 执行并返回结果。

use crate::query::{err, parse_i32_3};
use crate::session::Session;
use mw_play::{Action, ContainerOp, InvOp};
use mw_player::FrameInput;
use serde_json::{json, Value};

/// 解析并执行 `agent.action` 请求。
pub fn handle(s: &mut Session, req: &Value) -> Value {
    let action = match parse_action(s, req) {
        Ok(a) => a,
        Err(msg) => return err(&msg),
    };
    run_action(s, action)
}

/// 将 `Action` 入队、零时长刷新执行并返回 JSON 应答。
pub fn run_action(s: &mut Session, action: Action) -> Value {
    s.game.take_action_results();
    s.game.queue_action(action);
    s.flush(&FrameInput::default());
    let results = s.game.take_action_results();
    let Some(res) = results.into_iter().find(|r| r.action == action) else {
        return err("动作未返回结果");
    };
    let t_ms = s.game.clock_ms();
    match res.outcome {
        Ok(bytes) => {
            s.events
                .push(t_ms, "action", format!("op={} 成功：{action:?}", res.op));
            json!({
                "ok": true,
                "op": res.op,
                "output_len": bytes.len(),
                "handoff": res.handoff.map(|h| format!("{h:?}")),
            })
        }
        Err(reject) => {
            let reason = format!("{reject:?}");
            s.events
                .push(t_ms, "action", format!("op={} 被拒：{reason}", res.op));
            json!({
                "ok": false,
                "op": res.op,
                "error": format!("操作被拒绝：{reason}"),
            })
        }
    }
}

fn parse_action(s: &Session, req: &Value) -> Result<Action, String> {
    let kind = req
        .get("type")
        .or_else(|| req.get("action"))
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少 type 参数（可选：inv、container、craft、palette、throw、break、use_block、pickup）".to_owned())?;
    match kind {
        "inv" => Ok(Action::Inv(InvOp {
            kind: req_u8(req, "kind")?,
            slot: req_u16_or(req, "slot", 0)?,
            slot2: req_u16_or(req, "slot2", 0)?,
            button: req_u8_or(req, "button", 0)?,
        })),
        "container" => {
            let pos = req
                .get("pos")
                .and_then(parse_i32_3)
                .ok_or_else(|| "container 需要 pos:[x,y,z]".to_owned())?;
            Ok(Action::Container {
                pos,
                op: ContainerOp {
                    kind: req_u8(req, "kind")?,
                    slot: req_u16_or(req, "slot", 0)?,
                    count: req_u32_or(req, "count", 1)?,
                },
            })
        }
        "craft" => Ok(Action::Craft {
            dim: req_u8_or(req, "dim", 2)?,
            mode: req_u8_or(req, "mode", 1)?,
        }),
        "palette" => {
            let button = req_u8_or(req, "button", 0)?;
            let item = if let Some(n) = req.get("item").and_then(Value::as_u64) {
                n as u32
            } else if let Some(key) = req.get("item").and_then(Value::as_str) {
                let short = key.strip_prefix("base:").unwrap_or(key);
                s.items
                    .id(short)
                    .ok_or_else(|| format!("未知物品：{key}"))?
                    .0
            } else if button == 3 {
                0
            } else {
                return Err("palette 需要 item（物品名或序号）".to_owned());
            };
            Ok(Action::Palette { item, button })
        }
        "throw" => Ok(Action::Throw {
            from: req_u8_or(req, "from", 0)?,
            count: req_u32_or(req, "count", 1)?,
            aim: mw_play::encode_aim(s.game.player().look.yaw, s.game.player().look.pitch),
        }),
        "break" => {
            let pos = req
                .get("pos")
                .and_then(parse_i32_3)
                .ok_or_else(|| "break 需要 pos:[x,y,z]".to_owned())?;
            Ok(Action::Break {
                pos,
                face: req_u8_or(req, "face", 0)?,
            })
        }
        "use_block" => {
            let pos = req
                .get("pos")
                .and_then(parse_i32_3)
                .ok_or_else(|| "use_block 需要 pos:[x,y,z]".to_owned())?;
            Ok(Action::UseBlock {
                pos,
                face: req_u8_or(req, "face", 2)?,
                hand: req_u8_or(req, "hand", 0)?,
                look: req_u8_or(req, "look", 255)?,
            })
        }
        "pickup" => {
            let drop_id = req
                .get("drop_id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "pickup 需要 drop_id".to_owned())?;
            Ok(Action::Pickup { drop_id })
        }
        other => Err(format!("未知动作类型：{other}")),
    }
}

fn req_u8(req: &Value, k: &str) -> Result<u8, String> {
    let v = req
        .get(k)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("缺少整数参数 {k}"))?;
    u8::try_from(v).map_err(|_| format!("参数 {k} 超出 0..=255 范围"))
}

fn req_u8_or(req: &Value, k: &str, def: u8) -> Result<u8, String> {
    match req.get(k) {
        None => Ok(def),
        Some(_) => req_u8(req, k),
    }
}

fn req_u16_or(req: &Value, k: &str, def: u16) -> Result<u16, String> {
    match req.get(k) {
        None => Ok(def),
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| format!("参数 {k} 必须是整数"))?;
            u16::try_from(n).map_err(|_| format!("参数 {k} 超出 0..=65535 范围"))
        }
    }
}

fn req_u32_or(req: &Value, k: &str, def: u32) -> Result<u32, String> {
    match req.get(k) {
        None => Ok(def),
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| format!("参数 {k} 必须是整数"))?;
            u32::try_from(n).map_err(|_| format!("参数 {k} 超出 0..=u32::MAX 范围"))
        }
    }
}
