//! `Play` 场景下跨帧代理任务的启动与状态转换。

use crate::agent::{
    self, parse, parse_input,
    queue::{ActiveTask, TaskRunner},
    world,
};
use crate::voxel_app::Play;
use serde_json::Value;
use std::time::{Duration, Instant};

impl Play {
    /// 根据命令类型启动一个跨帧代理任务。
    pub(super) fn start_deferred(&mut self, item: agent::DeferredReq, runner: &mut TaskRunner) {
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
                self.immediate = true;
                agent::request_screenshot(path, item.reply);
            }
            "agent.frames" => match parse_input::parse_frames(&item.req) {
                Ok(n) => runner.start(
                    ActiveTask::Frames {
                        remaining: n,
                        total: n,
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.wait" => match parse::parse_wait(&item.req) {
                Ok(secs) => runner.start(
                    ActiveTask::Wait {
                        elapsed: Duration::ZERO,
                        target: Duration::from_secs_f32(secs),
                        events_from: agent::next_event_seq(),
                        reply: item.reply,
                    },
                    now,
                ),
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.act" => match parse::parse_act(&item.req) {
                Ok(req) => {
                    let target = Duration::from_secs_f32(req.seconds);
                    runner.start(
                        ActiveTask::Act {
                            req,
                            started: false,
                            elapsed: Duration::ZERO,
                            target,
                            events_from: agent::next_event_seq(),
                            reply: item.reply,
                        },
                        now,
                    );
                }
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.action" => match world::parse_action(&item.req) {
                Ok(action) => {
                    let _ = agent::take_action_results();
                    self.game.queue_action(action);
                    self.immediate = true;
                    runner.start(
                        ActiveTask::ActionWait {
                            sent_frames: 0,
                            reply: item.reply,
                        },
                        now,
                    );
                }
                Err(e) => item.send(agent::err_json(e)),
            },
            "agent.interact" => match parse::parse_interact(&item.req) {
                Ok(pos) => {
                    let target = [
                        pos[0] as f32 + 0.5,
                        pos[1] as f32 + 0.5,
                        pos[2] as f32 + 0.5,
                    ];
                    self.apply_look_at(target);
                    self.ensure_play_focus();
                    runner.start(
                        ActiveTask::Interact {
                            sent_press: false,
                            frames_left: 2,
                            reply: item.reply,
                        },
                        now,
                    );
                }
                Err(e) => item.send(agent::err_json(e)),
            },
            _ => item.send(agent::err_json(format!("未知延迟命令：{cmd}"))),
        }
    }
}
