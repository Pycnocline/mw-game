//! 弱网实测：匀速走直线，数被服务端拉回的次数和距离。脚下抬高到树梢以上，排除碰撞，只看联机同步。
//! 默认忽略，手动跑：
//! `WEAK_RTT=250 WEAK_LOSS=0.03 WEAK_TCP=1 cargo test --release -p mw-net --test weak_walk -- --ignored --nocapture`
#[allow(dead_code)]
mod weak_yard;

use mw_net::{Mode, PlayerPose, SessionEvent, SessionState};
use mw_network::netsim;
use mw_world::{BlockPos, ChunkPos, ChunkSource};
use std::time::{Duration, Instant};
use weak_yard::{env, join_with, percentile, Yard};

#[test]
#[ignore = "手动弱网测量"]
fn weak_walk() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: env("WEAK_UP", 0.0),
        client_up_mbps: env("WEAK_UP", 0.0),
    };
    let tcp = env("WEAK_TCP", 0) == 1;
    let speed: f32 = env("WEAK_SPEED", 5.6);
    let secs: u64 = env("WEAK_SECS", 40);
    let radius: i32 = env("WEAK_VIEW", 8);
    let yard = Yard::open_with(line, tcp);
    let mode = if tcp { Mode::Tcp } else { Mode::Quic };
    let me = join_with(yard.proxy.addr, &yard.pin, "me", yard.reg.clone(), mode);

    let mut feet: Option<[f32; 3]> = None;
    let (mut shown, mut pulls, mut pulled) = (Vec::new(), 0, Vec::new());
    let (mut gaps, mut last_presence) = (Vec::new(), None::<Instant>);
    let (mut walking, mut asked, mut stepped) = (None::<Instant>, Instant::now(), Instant::now());
    let deadline = Instant::now() + Duration::from_secs(secs + 60);
    let mut height = 0.0;

    while Instant::now() < deadline && walking.is_none_or(|t| t.elapsed().as_secs() < secs) {
        for event in me.session.poll_events() {
            match event {
                SessionEvent::StateChanged(SessionState::Connected { rtt_ms, .. }) => {
                    shown.push(u128::from(rtt_ms));
                }
                SessionEvent::StateChanged(s) => println!("状态 {s:?}"),
                SessionEvent::Spawn { feet: at } if feet.is_none() => {
                    height = at[1] + 30.0;
                    feet = Some(at);
                }
                SessionEvent::Presence {
                    correction,
                    received,
                    ..
                } => {
                    if let Some(before) = last_presence.replace(received) {
                        gaps.push(received.duration_since(before).as_millis());
                    }
                    if let (Some(pose), Some(at)) = (correction, feet.as_mut()) {
                        pulls += 1;
                        pulled.push(((at[0] - pose.feet[0]).abs() * 10.0) as u128);
                        *at = pose.feet;
                    }
                }
                _ => {}
            }
        }
        if let Some(at) = feet.as_mut() {
            // 先原地抬高一次，之后匀速向 +x 走。
            if walking.is_none() && !gaps.is_empty() {
                at[1] = height;
                walking = Some(Instant::now());
                stepped = Instant::now();
            }
            if walking.is_some() {
                at[0] += speed * stepped.elapsed().as_secs_f32();
            }
            stepped = Instant::now();
            me.session.set_pose(Some(PlayerPose {
                feet: *at,
                ..Default::default()
            }));
            if asked.elapsed() > Duration::from_millis(500) {
                asked = Instant::now();
                let c =
                    BlockPos::new(at[0].floor() as i32, at[1] as i32, at[2].floor() as i32).chunk();
                for dx in -radius..=radius {
                    for dz in -radius..=radius {
                        for dy in -3..=1 {
                            let _ =
                                me.source
                                    .try_generate(ChunkPos::new(c.x + dx, c.y + dy, c.z + dz));
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    println!(
        "== {} {line:?} 速度 {speed}",
        if tcp { "TCP" } else { "QUIC" }
    );
    println!("移动确认间隔：{}", percentile(gaps));
    println!("显示延迟：{}", percentile(shown));
    println!("拉回 {pulls} 次；距离（0.1 格）：{}", percentile(pulled));
}
