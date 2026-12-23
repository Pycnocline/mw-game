//! 弱网划船实测：真实服务端、真实会话，中间夹 `mw_network::netsim`。
//! 量按下前进几帧后船动、一帧最多跳多远、下船后船跳不跳、多久后服务端和别人看到的也停在那里。默认忽略，手动跑：
//! `WEAK_RTT=250 WEAK_LOSS=0.03 cargo test --release -p mw-net --test weak_boat -- --ignored --nocapture`
//! 加 `WEAK_TCP=1` 走 TCP。
#[allow(dead_code)] // 与其他载具测试共用，各用其中一部分
mod vehicle_rig;

use glam::Vec3;
use mw_net::{Mode, SessionCmd};
use mw_network::netsim;
use mw_player::FrameInput;
use std::cell::RefCell;
use vehicle_rig::{press, Stage, FLOOR};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    let set = std::env::var(name).ok();
    set.and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
#[ignore = "手动弱网测量"]
fn weak_boat() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: 0.,
        client_up_mbps: 0.,
    };
    let tcp = env("WEAK_TCP", 0) == 1;
    let mut s = Stage::open(if tcp { Mode::Tcp } else { Mode::Quic }, Some(line));
    let idle = FrameInput::default();
    s.run("进场", idle, |all| {
        all.iter().all(|c| c.ready && !c.others.is_empty())
    });
    s.all[0].session.send_server_command("/give boat");
    s.wait(idle, 2.0);
    let at = [17_000, FLOOR * 1000 + 800, 9_500];
    let place = SessionCmd::Boat {
        op: 0,
        id: 0,
        pos_mm: at,
    };
    s.all[0].session.send(place);
    s.run("放下船", idle, |all| {
        all.iter().all(|c| !c.boats.is_empty())
    });
    let ship = s.all[0].boats[0].0;
    assert!(s.all[0].game.board(ship));

    let feet = |all: &[vehicle_rig::Client; 2]| all[0].game.player().body.pos.as_vec3();
    let from = feet(&s.all);
    // 上船就划，不等服务端点头。
    let path = RefCell::new(Vec::<(f32, Vec3)>::new());
    for (forward, seconds) in [(1.0, 5.0), (0.0, 1.0)] {
        let start = std::time::Instant::now();
        s.run("划船", press(forward, false, false), |all| {
            path.borrow_mut().push((all[0].dt, feet(all)));
            start.elapsed().as_secs_f32() > seconds
        });
    }
    let path = path.into_inner();
    let frames = path.iter().position(|(_, p)| p.distance(from) > 0.001);
    let speed = |i: usize| (path[i].1 - path[i - 1].1) / path[i].0;
    let jump = (2..path.len())
        .map(|i| (speed(i) - speed(i - 1)).length() * path[i].0)
        .fold(0.0, f32::max);
    // 下船：自己看到的船留在原处，别人和服务端的船过一会儿也停在那里。
    let berth = |c: &vehicle_rig::Client| {
        let all = c.game.actor_instances(1.0);
        all.iter().find(|a| a.id == ship).map(|a| Vec3::from(a.pos))
    };
    let end = berth(&s.all[0]).expect("船还在");
    s.all[0].game.dismount();
    let start = std::time::Instant::now();
    let strayed = std::cell::Cell::new(0f32);
    let off = |at: Vec3| (at - end).with_y(0.0).length();
    s.run("服务端和别人的船停到位", idle, |all| {
        strayed.set(berth(&all[0]).map_or(f32::MAX, off).max(strayed.get()));
        // 脚步隔几十毫秒才报一次，最后不到一步的路服务端不知道。
        all.iter().all(|c| off(c.boats[0].1) < 0.4) && start.elapsed().as_secs_f32() > 1.0
    });
    println!(
        "往返 {} 毫秒，丢包 {}，{}：第 {:?} 帧动；一帧最多跳 {jump:.2} 格；划出 {:.1} 格；被拉回 {} 次；下船后自己看到的船最多挪 {:.2} 格，{:.1} 秒后人人看到的都在同一处",
        line.rtt_ms,
        line.loss,
        if tcp { "TCP" } else { "QUIC" },
        frames.map(|f| f + 1),
        end.distance(from),
        s.all[0].corrected,
        strayed.get(),
        start.elapsed().as_secs_f32(),
    );
    assert!(end.distance(from) > 15.0, "没划起来");
    assert!(frames.is_some_and(|f| f <= 1), "按下后没有马上动");
    assert!(jump < 0.3, "画面跳了 {jump} 格");
    assert!(strayed.get() < 0.4, "下船后船跳走 {} 格", strayed.get());
}
