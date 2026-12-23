//! 弱网走路实测：真实服务端、真实会话和真实的桌面端移动，中间夹 `mw_network::netsim`。
//! 数出人被拉回几次、每次多远。默认忽略，手动跑：
//! `WEAK_RTT=250 WEAK_LOSS=0.03 cargo test --release -p mw-net --test weak_walk -- --ignored --nocapture`
//! 加 `WEAK_TCP=1` 走 TCP。
#[allow(dead_code)] // 与其他弱网测试共用，各用其中一部分
mod weak_yard;

use glam::{Vec2, Vec3};
use mw_net::{Mode, PlayerPose, SessionEvent, SessionState};
use mw_network::netsim;
use mw_play::{PackConfig, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_scene::voxel::models::Models;
use std::time::{Duration, Instant};
use weak_yard::{env, join_on, Yard};

const FRAME: Duration = Duration::from_millis(8);

/// 一直往前走，撞上东西就跳，跳不过去就拐弯；每隔几秒换走和跑。
#[derive(Default)]
struct Walker {
    stuck: f32,
    turn: f32,
    clock: f32,
}

impl Walker {
    fn input(&mut self, game: &VoxelGame, dt: f32) -> FrameInput {
        self.clock += dt;
        let vel = game.player().body.vel;
        let slow = Vec2::new(vel.x, vel.z).length() < 1.;
        self.stuck = if slow { self.stuck + dt } else { 0. };
        if self.stuck > 1.2 {
            self.stuck = 0.;
            self.turn = 1.3;
        }
        // 平时也慢慢绕圈，走出折线和弧线。
        let mut yaw = 0.25 * (self.clock * 0.7).sin() * dt;
        let step = self.turn.min(6. * dt);
        self.turn -= step;
        yaw += step;
        let sprint = (self.clock / 5.) as u32 % 2 == 1;
        FrameInput {
            mouse_delta: Vec2::new(yaw / game.player().cfg.sensitivity, 0.),
            movement: MoveInput {
                forward: 1.,
                jump: self.stuck > 0.05 || (self.clock % 3.) < 0.1,
                sprint,
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

#[test]
#[ignore = "手动弱网测量"]
fn weak_walk() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: env("WEAK_UP", 0.),
        client_up_mbps: env("WEAK_UP", 0.),
    };
    let secs: u64 = env("WEAK_SECS", 60);
    let tcp = env("WEAK_TCP", 0) == 1;
    let mode = if tcp { Mode::Tcp } else { Mode::Quic };
    let yard = Yard::open_with(line, tcp);
    let (source, requests) = mw_net::RemoteChunkSource::pair();
    let cfg = mw_stream::StreamConfig {
        radius_h: env("WEAK_VIEW", 6),
        ..Default::default()
    };
    let packs = PackConfig {
        enable_factory: false,
        enable_vault: false,
        ..Default::default()
    };
    let models = Models::default();
    let mut game = VoxelGame::open_remote(&models, source.clone(), Vec3::ZERO, cfg, packs).unwrap();
    let me = join_on(
        yard.proxy.addr,
        &yard.pin,
        "me",
        game.registry_arc(),
        mode,
        (source, requests),
    );

    let (mut start, mut last, mut synced) = (None, Instant::now(), Instant::now());
    let mut walker = Walker::default();
    let (mut walked, mut replies) = (0f32, 0);
    let mut pulls: Vec<(f32, f32)> = Vec::new();
    let mut drops = 0;
    let opened = Instant::now();
    while start.is_none_or(|t: Instant| t.elapsed() < Duration::from_secs(secs)) {
        assert!(
            start.is_some() || opened.elapsed() < Duration::from_secs(60),
            "一分钟还没进服"
        );
        for event in me.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    game.apply_remote_chunk(pos, chunk)
                }
                SessionEvent::ChunkRevoked { pos } => game.revoke_remote_scene(pos),
                SessionEvent::StateChanged(SessionState::Reconnecting { last_error, .. }) => {
                    println!("掉线：{last_error}");
                    drops += 1;
                    game.suspend_remote();
                }
                SessionEvent::Presence { correction, .. } => {
                    replies += 1;
                    if let Some(c) = correction {
                        let before = game.player().body.pos;
                        let feet = game.replay_walk(c.pose.feet, &c.after);
                        me.session.retrace(&feet);
                        let far = game.player().body.pos.distance(before) as f32;
                        let at = start.map_or(0., |t| t.elapsed().as_secs_f32());
                        println!(
                            "{at:6.2} 秒 拉回 {far:.2} 格，从 {before:.2} 到 {:?}",
                            c.pose.feet
                        );
                        pulls.push((at, far));
                    }
                }
                _ => {}
            }
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        let input = if start.is_some() {
            walker.input(&game, dt)
        } else {
            FrameInput::default()
        };
        let before = game.player().body.pos;
        game.frame(&input, dt);
        if game.remote_ready() {
            walked += game.player().body.pos.distance(before) as f32;
            start.get_or_insert_with(Instant::now);
            let player = game.player();
            me.session.set_pose(Some(PlayerPose {
                feet: player.body.pos.as_vec3().to_array(),
                yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
                crouching: player.body.crouching,
                ..Default::default()
            }));
        } else {
            me.session.set_pose(None);
        }
        if synced.elapsed() >= Duration::from_millis(250) {
            synced = Instant::now();
            me.session.set_loaded_chunks(game.loaded_chunks());
        }
        std::thread::sleep(FRAME.saturating_sub(last.elapsed()));
    }
    let total: f32 = pulls.iter().map(|p| p.1).sum();
    let worst = pulls.iter().fold(0f32, |m, p| m.max(p.1));
    println!(
        "== {line:?}：{secs} 秒走了 {walked:.0} 格，位置回复 {replies} 次，掉线 {drops} 次，\
         拉回 {} 次，共 {total:.1} 格，最远 {worst:.2} 格",
        pulls.len()
    );
}
