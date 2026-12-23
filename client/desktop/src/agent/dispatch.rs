//! 非游戏局场景（标题界面与性能测试页）的代理命令处理与共享输入注入。

use crate::agent::{
    self, inject, parse, parse_input,
    queue::{ActiveTask, TaskRunner, TickStep},
};
use serde_json::{json, Value};
use std::time::Instant;
use winit::event_loop::ActiveEventLoop;

/// 在标题或性能测试等非游玩场景驱动代理邮箱与跨帧等待。
pub fn pump_non_play(
    screen: &str,
    window: &winit::window::Window,
    events: &ActiveEventLoop,
    runner: &mut TaskRunner,
) {
    if !agent::active() {
        return;
    }
    let size = window.inner_size();
    agent::set_window_size(size.width, size.height);
    agent::poll_shot_timeout();

    let mut quit = false;
    agent::drain_mailbox(|req| {
        let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
        match cmd {
            "agent.state" => json!({
                "ok": true,
                "mode": "survival",
                "screen": screen,
                "player": Value::Null,
                "held": Value::Null,
                "target": Value::Null,
                "game_time_ms": 0,
                "day_time": 0,
                "weather": "",
            }),
            "agent.ui" => json!({
                "ok": true,
                "screen": screen,
                "elements": agent::ui_snapshot(),
            }),
            "agent.events" => json!({
                "ok": true,
                "events": agent::events_since(parse::parse_events(req)),
            }),
            "agent.key" => match parse_input::parse_key_req(req) {
                Ok(kr) => {
                    inject::push_egui_key(&kr.key, kr.action);
                    window.request_redraw();
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.mouse" => match parse_input::parse_mouse_req(req) {
                Ok(mr) => {
                    inject::push_egui_mouse(&mr);
                    window.request_redraw();
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.text" => match parse_input::parse_text_req(req) {
                Ok(t) => {
                    agent::push_egui_event(egui::Event::Text(t));
                    window.request_redraw();
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.quit" => {
                quit = true;
                json!({"ok": true, "quitting": true})
            }
            "agent.save" => agent::err_json("当前在菜单界面，没有可保存的游戏局"),
            other => agent::err_json(format!("当前处于 {screen} 界面，不支持命令 {other}")),
        }
    });
    if quit {
        events.exit();
        return;
    }

    match runner.tick(Instant::now()) {
        TickStep::FinishFrames { total, reply } => {
            let _ = reply.send(json!({"ok": true, "frames": total}));
        }
        TickStep::FinishWait { events_from, reply } => {
            let _ = reply.send(json!({
                "ok": true,
                "screen": screen,
                "events": agent::events_since(events_from),
            }));
        }
        _ => {}
    }

    if !runner.busy() {
        if let Some(item) = agent::pop_deferred() {
            let cmd = item
                .req
                .get("cmd")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let now = Instant::now();
            match cmd.as_str() {
                "agent.screenshot" => {
                    let path = parse_input::parse_screenshot_path(&item.req);
                    agent::request_screenshot(path, item.reply);
                    window.request_redraw();
                }
                "agent.frames" => match parse_input::parse_frames(&item.req) {
                    Ok(n) => {
                        runner.start(
                            ActiveTask::Frames {
                                remaining: n,
                                total: n,
                                reply: item.reply,
                            },
                            now,
                        );
                        window.request_redraw();
                    }
                    Err(e) => item.send(agent::err_json(e)),
                },
                "agent.wait" => match parse::parse_wait(&item.req) {
                    Ok(secs) => runner.start(
                        ActiveTask::Wait {
                            elapsed: std::time::Duration::ZERO,
                            target: std::time::Duration::from_secs_f32(secs),
                            events_from: agent::next_event_seq(),
                            reply: item.reply,
                        },
                        now,
                    ),
                    Err(e) => item.send(agent::err_json(e)),
                },
                other => item.send(agent::err_json(format!(
                    "当前处于 {screen} 界面，不支持命令 {other}"
                ))),
            }
        }
    }
}
