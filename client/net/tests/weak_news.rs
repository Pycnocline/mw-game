//! 往返很长时，没有变化就不该一直查背包、体征和聊天。
#[allow(dead_code)] // 与其他弱网测试共用，各用其中一部分
mod weak_yard;

use mw_net::{Mode, SessionCmd, SessionEvent, SessionState};
use mw_network::netsim;
use std::time::{Duration, Instant};
use weak_yard::{join, join_with, Yard};

#[test]
fn a_quiet_player_on_a_long_line_stops_polling() {
    let yard = Yard::open(netsim::Line {
        rtt_ms: 250,
        loss: 0.0,
        server_up_mbps: 30.0,
        client_up_mbps: 30.0,
    });
    let me = join(yard.proxy.addr, &yard.pin, "me", yard.reg.clone());
    let wait = |secs| {
        let start = Instant::now();
        let mut stocked = false;
        while start.elapsed() < Duration::from_secs(secs) {
            for event in me.session.poll_events() {
                stocked |= matches!(event, SessionEvent::Inventory { .. });
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        stocked
    };
    assert!(wait(3), "没收到背包");
    let traffic = me.session.traffic().expect("会话已建立");
    traffic.take();
    wait(5);
    let seen = traffic.take();
    let count = |kind| seen.get(kind).map_or(0, |t| t.requests);
    println!("{seen:?}");
    assert!(count("news") >= 1, "没有在等通知：{seen:?}");
    // 定时查询时五秒里各有十几次；现在只剩兜底的一两次。
    assert!(count("inventory") <= 3, "{seen:?}");
    assert!(count("chat") <= 3, "{seen:?}");
}

/// 走 TCP 时每人要好几条连接，都从同一个地址来。
#[test]
fn four_tcp_players_behind_one_address_all_stay_connected() {
    let line = netsim::Line {
        rtt_ms: 20,
        loss: 0.0,
        server_up_mbps: 100.0,
        client_up_mbps: 100.0,
    };
    let yard = Yard::open_with(line, true);
    let players = ["one", "two", "three", "four"].map(|name| {
        join_with(
            yard.proxy.addr,
            &yard.pin,
            name,
            yard.reg.clone(),
            Mode::Tcp,
        )
    });
    let start = Instant::now();
    let (mut joined, mut answered) = ([0; 4], [0; 4]);
    let mut acted = start;
    while start.elapsed() < Duration::from_secs(8) {
        for (i, p) in players.iter().enumerate() {
            for event in p.session.poll_events() {
                match event {
                    SessionEvent::HandshakeAccepted { .. } => joined[i] += 1,
                    // 挖不挖得动不要紧，要的是命令那条连接也用上。
                    SessionEvent::CommandAck { .. } | SessionEvent::CommandErr { .. } => {
                        answered[i] += 1;
                    }
                    SessionEvent::StateChanged(SessionState::Reconnecting { .. }) => {
                        panic!("第 {i} 人断线重连");
                    }
                    _ => {}
                }
            }
        }
        if acted.elapsed() > Duration::from_secs(1) {
            acted = Instant::now();
            for p in &players {
                p.session.send(SessionCmd::BreakBlock { pos: [0, 0, 0] });
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(joined, [1; 4]);
    assert!(answered.iter().all(|&n| n >= 3), "{answered:?}");
}
