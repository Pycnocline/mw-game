//! 视角、移动输入与方块交互命令：`agent.look`、`agent.act`、`agent.wait`、`agent.interact`。

use crate::query::{err, parse_i32_3, state_json};
use crate::session::{Session, DT};
use crate::window::OpenWindow;
use glam::Vec3;
use mw_player::FrameInput;
use serde_json::{json, Value};

/// 处理 `agent.look`。
pub fn look(s: &mut Session, req: &Value) -> Value {
    if let Some(at) = req.get("at") {
        let Some(at) = parse_f32_3(at) else {
            return err("at 必须是 3 个数字 [x,y,z]");
        };
        aim_at(s, Vec3::from_array(at).as_dvec3());
    } else if let (Some(yaw), Some(pitch)) = (
        req.get("yaw").and_then(Value::as_f64),
        req.get("pitch").and_then(Value::as_f64),
    ) {
        let p = s.game.player_mut();
        let limit = p.cfg.pitch_limit;
        p.look.yaw = yaw as f32;
        p.look.pitch = (pitch as f32).clamp(-limit, limit);
    } else {
        return err("需要提供 {yaw, pitch} 或 {at:[x,y,z]}");
    }
    // 刷新准星目标但不推进游戏时间。
    s.flush(&FrameInput::default());
    let mut v = state_json(s);
    v["ok"] = json!(true);
    v
}

/// 让玩家视角对准世界坐标 `target`。
pub fn aim_at(s: &mut Session, target: glam::DVec3) {
    let eye = s.game.player().body.eye();
    let d = (target - eye).as_vec3();
    let len = d.length();
    if len < 1e-5 {
        return;
    }
    let yaw = d.x.atan2(-d.z);
    let pitch = (d.y / len).clamp(-1.0, 1.0).asin();
    let p = s.game.player_mut();
    p.look.yaw = yaw;
    p.look.pitch = pitch.clamp(-p.cfg.pitch_limit, p.cfg.pitch_limit);
}

/// 处理 `agent.act`：按固定步长 0.05 秒推进逻辑输入。
pub fn act(s: &mut Session, req: &Value) -> Value {
    let seconds = req
        .get("seconds")
        .and_then(Value::as_f64)
        .unwrap_or(f64::from(DT));
    if !seconds.is_finite() || !(0.0..=600.0).contains(&seconds) {
        return err("seconds 必须是 0..=600 之间的有限数");
    }
    let steps = (seconds / f64::from(DT)).round().max(0.0) as u32;
    let forward = f_bool(req, "forward") - f_bool(req, "back");
    let right = f_bool(req, "right") - f_bool(req, "left");
    let jump = req.get("jump").and_then(Value::as_bool).unwrap_or(false);
    let sneak = req.get("sneak").and_then(Value::as_bool).unwrap_or(false);
    let sprint = req.get("sprint").and_then(Value::as_bool).unwrap_or(false);
    let attack = req.get("attack").and_then(Value::as_bool).unwrap_or(false);
    let use_btn = req.get("use").and_then(Value::as_bool).unwrap_or(false);
    let pick = req.get("pick").and_then(Value::as_bool).unwrap_or(false);
    let slot_key = match req.get("slot") {
        Some(v) => {
            let Some(n) = v.as_u64() else {
                return err("slot 必须是 0..=8 的整数");
            };
            if n > 8 {
                return err("slot 必须在 0..=8 范围内");
            }
            Some(n as usize)
        }
        None => None,
    };
    let scroll = match req.get("scroll") {
        Some(v) => {
            let Some(n) = v.as_i64() else {
                return err("scroll 必须是整数");
            };
            n as i32
        }
        None => 0,
    };
    let since_seq = s.events.last_seq();
    let count = if steps == 0 && (slot_key.is_some() || scroll != 0 || use_btn || pick) {
        1
    } else {
        steps
    };
    for i in 0..count {
        let mut inp = FrameInput::default();
        inp.movement.forward = forward;
        inp.movement.right = right;
        inp.movement.jump = jump;
        inp.movement.sneak = sneak;
        inp.movement.sprint = sprint;
        inp.sprint_pressed = sprint && i == 0;
        inp.attack_held = attack;
        inp.creative_break = attack && s.mode == mw_play::Mode::Creative;
        inp.use_pressed = use_btn && i == 0;
        inp.use_held = use_btn;
        if i == 0 {
            inp.slot_key = slot_key;
            inp.scroll = scroll;
        }
        inp.held_tool = mw_play::held_mining_tool(&mw_play::Survival {
            inv: &mut s.inv,
            items: &s.items,
            mode: s.mode,
        });
        if steps == 0 {
            s.flush(&inp);
        } else {
            s.step(&inp);
        }
        if pick && i == 0 {
            let target = s.last_out.as_ref().and_then(|o| o.target);
            let eye = s.game.player().body.eye().as_vec3().to_array();
            let dir = s.game.player().look.direction().to_array();
            let mut surv = mw_play::Survival {
                inv: &mut s.inv,
                items: &s.items,
                mode: s.mode,
            };
            if let Some(note) = s.game.pick_look(&mut surv, target, eye, dir) {
                s.events.push(s.game.clock_ms(), "notice", note);
            }
        }
    }
    let events: Vec<Value> = s
        .events
        .since(since_seq)
        .into_iter()
        .map(|e| e.to_json())
        .collect();
    json!({
        "ok": true,
        "steps": steps,
        "state": state_json(s),
        "events": events,
    })
}

/// 处理 `agent.wait`：只推进时间。
pub fn wait(s: &mut Session, req: &Value) -> Value {
    let Some(seconds) = req.get("seconds").and_then(Value::as_f64) else {
        return err("缺少 seconds 数字参数");
    };
    if !seconds.is_finite() || !(0.0..=600.0).contains(&seconds) {
        return err("seconds 必须是 0..=600 之间的有限数");
    }
    let steps = (seconds / f64::from(DT)).round().max(0.0) as u32;
    let since_seq = s.events.last_seq();
    for _ in 0..steps {
        s.step(&FrameInput::default());
    }
    let events: Vec<Value> = s
        .events
        .since(since_seq)
        .into_iter()
        .map(|e| e.to_json())
        .collect();
    json!({
        "ok": true,
        "steps": steps,
        "state": state_json(s),
        "events": events,
    })
}

/// 处理 `agent.interact`：瞄准方块中心并右键（零时长刷新，不推进游戏时间）。
pub fn interact(s: &mut Session, req: &Value) -> Value {
    let Some(pos) = req.get("pos").and_then(parse_i32_3) else {
        return err("需要提供 pos:[x,y,z]");
    };
    let center = Vec3::new(
        pos[0] as f32 + 0.5,
        pos[1] as f32 + 0.5,
        pos[2] as f32 + 0.5,
    );
    aim_at(s, center.as_dvec3());
    // 先刷新准星命中，再触发右键。
    s.flush(&FrameInput::default());
    let inp = FrameInput {
        use_pressed: true,
        use_held: true,
        ..FrameInput::default()
    };
    s.flush(&inp);
    json!({
        "ok": true,
        "window": s.window.as_ref().map(OpenWindow::screen_name),
        "state": state_json(s),
    })
}

fn f_bool(req: &Value, key: &str) -> f32 {
    if req.get(key).and_then(Value::as_bool).unwrap_or(false) {
        1.0
    } else {
        0.0
    }
}

fn parse_f32_3(v: &Value) -> Option<[f32; 3]> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let x = a[0].as_f64()? as f32;
    let y = a[1].as_f64()? as f32;
    let z = a[2].as_f64()? as f32;
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return None;
    }
    Some([x, y, z])
}
