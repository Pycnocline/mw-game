//! 真实套接字走一遍：客户端经中继和开服端，到达本机回声服务并收到回包。
use mw_relay::RelayConfig;
use std::{net::UdpSocket, sync::mpsc, thread, time::Duration};

/// 找一个当前空闲的端口。
fn free_port() -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().port()
}

#[test]
fn packets_go_both_ways_through_the_relay() {
    let echo = UdpSocket::bind("127.0.0.1:0").unwrap();
    let server = echo.local_addr().unwrap();
    thread::spawn(move || {
        let mut buf = [0; 2048];
        while let Ok((n, from)) = echo.recv_from(&mut buf) {
            // 回包带上看到的来源地址，好核对两个玩家没有挤在一个地址上。
            let mut back = buf[..n].to_vec();
            back.extend_from_slice(format!(" {}", from.ip()).as_bytes());
            let _ = echo.send_to(&back, from);
        }
    });
    let control = free_port();
    let config = RelayConfig {
        rooms: 1,
        base_port: free_port(),
        key: b"k".to_vec(),
        ..RelayConfig::default()
    };
    let ip = "127.0.0.1".parse().unwrap();
    thread::spawn(move || mw_relayd::serve(ip, control, config));
    let relay = (ip, control).into();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        mw_relayd::join(relay, server, [9; 16], "k".into(), move |port| {
            let _ = tx.send(port);
        })
    });
    let port = rx.recv_timeout(Duration::from_secs(10)).expect("没登记上");
    let mut sources = Vec::new();
    for name in ["a", "b"] {
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        client
            .send_to(name.as_bytes(), ("127.0.0.1", port))
            .unwrap();
        let mut buf = [0; 2048];
        let n = client.recv(&mut buf).expect("没收到回包");
        let text = String::from_utf8_lossy(&buf[..n]).into_owned();
        let (got, source) = text.split_once(' ').unwrap();
        assert_eq!(got, name);
        sources.push(source.to_owned());
    }
    if cfg!(target_os = "linux") {
        assert_ne!(sources[0], sources[1]);
    }
}
