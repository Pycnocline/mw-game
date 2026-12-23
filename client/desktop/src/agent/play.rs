//! 代理命令在 `Play` 场景内的主循环驱动与命令分发。

use crate::agent::{
    self,
    parse::{self, LookReq},
    parse_input,
    queue::{TaskRunner, TickStep},
    world,
};
use crate::voxel_app::Play;
use mw_ui::Action as UiBind;
use serde_json::{json, Value};
use std::time::Instant;
use winit::event::Ime;
use winit::event_loop::ActiveEventLoop;

impl Play {
    /// 每帧在 `Play` 中驱动代理邮箱与跨帧任务（不阻塞渲染）。
    pub(crate) fn pump_agent(&mut self, events: &ActiveEventLoop, runner: &mut TaskRunner) {
        if !agent::active() {
            return;
        }
        let size = self.window.inner_size();
        agent::set_window_size(size.width, size.height);
        agent::poll_shot_timeout();
        let recent = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
        agent::sync_chat(self.game.global_time_ms(), &recent);

        let mut pending_quit = false;
        agent::drain_mailbox(|req| {
            let (resp, quit) = self.agent_immediate(req);
            if quit {
                pending_quit = true;
            }
            resp
        });
        if pending_quit {
            self.save_on_exit();
            events.exit();
            return;
        }

        match runner.tick(Instant::now()) {
            TickStep::Pending => {}
            TickStep::StartAct => {
                if let Some(act) = runner.current_act().cloned() {
                    self.start_act_inputs(&act);
                }
            }
            TickStep::FinishAct {
                act,
                events_from,
                reply,
            } => {
                self.release_act_inputs(&act);
                let state = world::state_json(&self.game, &self.vui.ui, &self.overlay);
                let _ = reply.send(json!({
                    "ok": true,
                    "state": state,
                    "events": agent::events_since(events_from),
                }));
            }
            TickStep::FinishWait { events_from, reply } => {
                let state = world::state_json(&self.game, &self.vui.ui, &self.overlay);
                let _ = reply.send(json!({
                    "ok": true,
                    "state": state,
                    "events": agent::events_since(events_from),
                }));
            }
            TickStep::FinishFrames { total, reply } => {
                let _ = reply.send(json!({"ok": true, "frames": total}));
            }
            TickStep::PressInteract => {
                self.inject_bind(UiBind::Use, true);
                self.immediate = true;
            }
            TickStep::FinishInteract { reply } => {
                self.inject_bind(UiBind::Use, false);
                let _ = reply.send(json!({
                    "ok": true,
                    "screen": world::screen_name(&self.vui.ui, &self.overlay),
                }));
            }
            TickStep::PollAction { timed_out, reply } => {
                let results = agent::take_action_results();
                if let Some(last) = results.last() {
                    runner.finish_action_wait();
                    let resp = match &last.outcome {
                        Ok(out) => json!({
                            "ok": true,
                            "op": last.op,
                            "accepted": true,
                            "output_bytes": out.len(),
                            "handoff": last.handoff.map(|h| format!("{h:?}")),
                        }),
                        Err(e) => json!({
                            "ok": true,
                            "op": last.op,
                            "accepted": false,
                            "reject": format!("{e:?}"),
                        }),
                    };
                    let _ = reply.send(resp);
                } else if timed_out {
                    let _ = reply.send(agent::err_json("等待 ActionResult 超时"));
                }
            }
        }

        if !runner.busy() {
            if let Some(deferred) = agent::pop_deferred() {
                self.start_deferred(deferred, runner);
            }
        }
    }

    fn agent_immediate(&mut self, req: &Value) -> (Value, bool) {
        let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
        let resp = match cmd {
            "agent.state" => {
                let mut v = world::state_json(&self.game, &self.vui.ui, &self.overlay);
                if let Some(obj) = v.as_object_mut() {
                    crate::agent::scene::append_extra_state(
                        obj,
                        &self.game,
                        self.net.is_some(),
                        self.particles.active_count(),
                    );
                }
                v
            }
            "agent.inventory" => {
                let mut v = world::inventory_json(&self.vui.ui);
                if let Some(obj) = v.as_object_mut() {
                    crate::agent::scene::append_extra_inv(obj, &self.vui.ui);
                }
                v
            }
            "agent.actors" => crate::agent::scene::actors_json(&self.game, req),
            "agent.drops" => crate::agent::scene::drops_json(&self.game, &self.vui.ui, req),
            "agent.spawn_actor" => {
                crate::agent::scene::spawn_actor_json(&mut self.game, self.net.is_some(), req)
            }
            "agent.set_blocks" => {
                crate::agent::scene::set_blocks_json(&mut self.game, self.net.is_some(), req)
            }
            "agent.trials" => crate::agent::scene::trials_json(),
            "agent.look" => match parse::parse_look(req) {
                Ok(LookReq::Angles { yaw, pitch }) => {
                    let look = &mut self.game.player_mut().look;
                    look.yaw = yaw;
                    look.pitch = pitch.clamp(-1.55, 1.55);
                    self.immediate = true;
                    json!({"ok": true, "yaw": look.yaw, "pitch": look.pitch})
                }
                Ok(LookReq::At(at)) => {
                    let (yaw, pitch) = self.apply_look_at(at);
                    json!({"ok": true, "yaw": yaw, "pitch": pitch})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.blocks" => match parse::parse_blocks(req) {
                Ok(r) => world::blocks_json(&self.game, r),
                Err(e) => agent::err_json(e),
            },
            "agent.find" => match parse::parse_find(req) {
                Ok(r) => world::find_json(&self.game, &r),
                Err(e) => agent::err_json(e),
            },
            "agent.command" => self.agent_command(req),
            "agent.window" => world::window_json(&self.vui.ui, &self.overlay),
            "agent.window_click" => self.agent_window_click(req),
            "agent.events" => {
                json!({"ok": true, "events": agent::events_since(parse::parse_events(req))})
            }
            "agent.save" => {
                self.save();
                json!({"ok": true})
            }
            "agent.quit" => return (json!({"ok": true, "quitting": true}), true),
            "agent.key" => match parse_input::parse_key_req(req) {
                Ok(kr) => {
                    self.inject_key(&kr);
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.mouse" => match parse_input::parse_mouse_req(req) {
                Ok(mr) => {
                    self.inject_mouse(&mr);
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.text" => match parse_input::parse_text_req(req) {
                Ok(t) => {
                    self.ime_event(Ime::Commit(t.clone()));
                    agent::push_egui_event(egui::Event::Text(t));
                    self.immediate = true;
                    json!({"ok": true})
                }
                Err(e) => agent::err_json(e),
            },
            "agent.ui" => json!({
                "ok": true,
                "screen": world::screen_name(&self.vui.ui, &self.overlay),
                "elements": agent::ui_snapshot(),
            }),
            other => agent::err_json(format!("未知代理命令：{other}")),
        };
        (resp, false)
    }

    fn agent_command(&mut self, req: &Value) -> Value {
        let text = match parse::parse_command(req) {
            Ok(t) => t,
            Err(e) => return agent::err_json(e),
        };
        let before = self.overlay.chat.log.len();
        let line = if text.starts_with('/') {
            text
        } else {
            format!("/{text}")
        };
        let submitted = match mw_chat::parse(&line) {
            Ok(cmd) => mw_chat::Submitted::Command(cmd),
            Err(e) => mw_chat::Submitted::Invalid(e),
        };
        if self.net.is_some() {
            self.submit_remote(submitted);
            let recent = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
            let lines: Vec<String> = recent.iter().skip(before).map(|l| l.text.clone()).collect();
            agent::sync_chat(self.game.global_time_ms(), &recent);
            return json!({"ok": true, "remote": true, "lines": lines});
        }
        self.overlay
            .submit(submitted, &mut self.game, &mut self.vui.ui);
        let recent = self.overlay.chat.log.recent(self.overlay.chat.log.len(), 0);
        let lines: Vec<String> = recent.iter().skip(before).map(|l| l.text.clone()).collect();
        agent::sync_chat(self.game.global_time_ms(), &recent);
        json!({"ok": true, "lines": lines})
    }

    fn agent_window_click(&mut self, req: &Value) -> Value {
        let click = match parse::parse_window_click(req) {
            Ok(c) => c,
            Err(e) => return agent::err_json(e),
        };
        let Some(slot) = click.slot else {
            return agent::err_json("桌面端 window_click 需要指定 slot");
        };
        self.game.queue_action(mw_play::Action::Inv(mw_play::InvOp {
            kind: if click.shift { 2 } else { 0 },
            slot,
            slot2: slot,
            button: click.button,
        }));
        self.immediate = true;
        json!({"ok": true, "queued": true, "slot": slot})
    }
}
