//! 弱网开车实测：真实服务端、真实会话和真实的驾驶，中间夹 `mw_network::netsim`。
//! 量按下油门几帧后车动、画面一帧最多跳多远、停下后和别人看到的差多少。默认忽略，手动跑：
//! `WEAK_RTT=250 WEAK_LOSS=0.03 cargo test --release -p mw-net --test weak_drive -- --ignored --nocapture`
//! 加 `WEAK_TCP=1` 走 TCP。
#[allow(dead_code)] // 与另一项载具测试共用，各用其中一部分
mod vehicle_rig;

use glam::Vec3;
use mw_net::Mode;
use mw_network::netsim;
use mw_player::{FrameInput, MoveInput};
use vehicle_rig::{press, Stage, CORE};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    let set = std::env::var(name).ok();
    set.and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn go(forward: f32, right: f32, jump: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            right,
            jump,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    }
}

#[test]
#[ignore = "手动弱网测量"]
fn weak_drive() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: env("WEAK_UP", 0.),
        client_up_mbps: env("WEAK_UP", 0.),
    };
    let tcp = env("WEAK_TCP", 0) == 1;
    let mut s = Stage::open(if tcp { Mode::Tcp } else { Mode::Quic }, Some(line));
    let idle = FrameInput::default();
    s.run("进场", idle, |all| {
        all.iter().all(|c| {
            c.ready && !c.others.is_empty() && c.game.block(CORE).is_some_and(|b| b.0 != 0)
        })
    });
    let core = [CORE.x, CORE.y, CORE.z].map(|v| v as f32 + 0.5);
    s.all[0].look_at(Vec3::from(core));
    s.run("出发", press(0.0, false, true), |all| {
        all[0].game.driving().is_some() && all.iter().all(|c| c.car().is_some())
    });
    s.wait(idle, 3.0);

    // 每帧记下位置；一帧之间走的路和前后两帧差得多，就是跳了。
    let path = std::cell::RefCell::new(Vec::<(f32, Vec3)>::new());
    let legs = [
        (go(1.0, 0.0, false), 1.6),
        (go(1.0, 0.5, false), 0.5),
        (go(1.0, -0.5, false), 0.5),
        (go(0.0, 0.0, true), 1.5),
        (go(-1.0, 0.0, false), 1.5),
        // 走 TCP 时别人那边更新得慢，多等一会儿。
        (go(0.0, 0.0, true), 6.0),
    ];
    let mut waits = Vec::new();
    for (input, seconds) in legs {
        let from = path.borrow().len();
        let begin = std::time::Instant::now();
        s.run("一段路", input, |all| {
            let at = all[0].car().expect("车还在").0;
            path.borrow_mut().push((all[0].dt, at));
            if env("WEAK_LOG", 0) == 1 && path.borrow().len() % 10 == 0 {
                let there = all[1].car().map(|c| c.0);
                println!(
                    "{} 自己 {at:.1} 别人看 {there:.1?} 在开 {:?} {}",
                    path.borrow().len(),
                    all[0].game.driving(),
                    all[0].tells
                );
            }
            begin.elapsed().as_secs_f32() > seconds
        });
        waits.push(from);
    }
    let path = path.into_inner();
    let first = path[0].1;
    let frames = path
        .iter()
        .position(|(_, p)| p.distance(first) > 1e-3)
        .unwrap()
        + 1;
    let speed = |i: usize| (path[i].1 - path[i - 1].1) / path[i].0.max(1e-3);
    let hops = (2..path.len()).map(|i| ((speed(i) - speed(i - 1)).length() * path[i].0, i));
    let worst = hops.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let around = &path[worst.1.saturating_sub(4)..(worst.1 + 4).min(path.len())];
    println!("跳得最多的前后几帧：{around:?}");
    let run = path
        .iter()
        .map(|(_, p)| p.distance(first))
        .fold(0.0, f32::max);
    let [a, b] = [0, 1].map(|i| s.all[i].car().unwrap().0);
    println!(
        "往返 {} 毫秒，丢包 {}，{}：按下到第 {frames} 帧动；一帧最多跳 {:.2} 格（第 {} 帧，各段从 {waits:?} 起）；最远开出 {run:.1} 格；停下后两边差 {:.2} 格",
        line.rtt_ms,
        line.loss,
        if tcp { "TCP" } else { "QUIC" },
        worst.0,
        worst.1,
        a.distance(b)
    );
    assert!(run > 10.0, "没开起来");
    assert!(frames <= 3, "按下后第 {frames} 帧才动");
    assert!(worst.0 < 0.3, "画面跳了 {} 格", worst.0);
    assert!(a.distance(b) < 0.2, "停下后差 {}", a.distance(b));
}
