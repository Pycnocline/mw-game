//! 登记、转发、过期和限额。
use super::*;
use crate::{Agent, AgentEvent};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([10, 0, 0, 1], port))
}

fn config(key: &str) -> RelayConfig {
    RelayConfig {
        rooms: 2,
        sessions: 2,
        bytes_per_second: 1000,
        key: key.into(),
        ..RelayConfig::default()
    }
}

/// 让一个开服端从 `from` 走完登记，返回分到的端口或拒绝原因。
fn register(relay: &mut Relay, agent: &mut Agent, from: SocketAddr, now: u64) -> AgentEvent {
    let mut out = agent.tick();
    loop {
        let back = relay.receive(CONTROL, from, &out, now).expect("中继应回话");
        match agent.receive(&back.data) {
            Some(AgentEvent::Send(next)) => out = next,
            Some(event) => return event,
            None => panic!("开服端看不懂回复"),
        }
    }
}

#[test]
fn a_client_reaches_the_host_and_hears_back() {
    let mut relay = Relay::new(config("口令")).unwrap();
    let mut agent = Agent::new([5; 16], "口令".into());
    let host = addr(1);
    let AgentEvent::Registered(port) = register(&mut relay, &mut agent, host, 0) else {
        panic!("登记失败");
    };
    let socket = usize::from(port - relay.config.base_port) + 1;
    let up = relay.receive(socket, addr(2), b"ping", 1).unwrap();
    assert_eq!((up.socket, up.to), (CONTROL, host));
    let Some(AgentEvent::Forward { session, payload }) = agent.receive(&up.data) else {
        panic!("开服端应收到数据");
    };
    assert_eq!(payload, b"ping");
    let back = encode(&Message::Data {
        session,
        payload: b"pong",
    });
    let stranger = relay.receive(CONTROL, addr(9), &back, 2);
    assert!(stranger.is_none(), "别人冒充不了开服端");
    let down = relay.receive(CONTROL, host, &back, 2).unwrap();
    assert_eq!(
        (down.socket, down.to, down.data),
        (socket, addr(2), b"pong".to_vec())
    );
}

#[test]
fn wrong_key_full_house_and_the_same_port_again() {
    let mut relay = Relay::new(config("口令")).unwrap();
    let mut wrong = Agent::new([1; 16], "别的".into());
    assert_eq!(
        register(&mut relay, &mut wrong, addr(1), 0),
        AgentEvent::Refused(Refusal::Key)
    );
    let mut ports = Vec::new();
    for i in 1..=2u8 {
        let mut agent = Agent::new([i; 16], "口令".into());
        let event = register(&mut relay, &mut agent, addr(u16::from(i)), 0);
        let AgentEvent::Registered(port) = event else {
            panic!("登记失败");
        };
        ports.push(port);
    }
    assert_ne!(ports[0], ports[1]);
    let mut third = Agent::new([3; 16], "口令".into());
    assert_eq!(
        register(&mut relay, &mut third, addr(3), 0),
        AgentEvent::Refused(Refusal::Full)
    );
    relay.expire(ROOM_IDLE_MS + 1);
    let mut again = Agent::new([2; 16], "口令".into());
    assert_eq!(
        register(&mut relay, &mut again, addr(7), ROOM_IDLE_MS + 2),
        AgentEvent::Registered(ports[1]),
        "同一房间标识回到同一端口"
    );
}

#[test]
fn sessions_and_rate_are_capped() {
    let mut relay = Relay::new(config("")).unwrap();
    let mut agent = Agent::new([5; 16], String::new());
    let AgentEvent::Registered(port) = register(&mut relay, &mut agent, addr(1), 0) else {
        panic!("登记失败");
    };
    let socket = usize::from(port - relay.config.base_port) + 1;
    assert!(relay.receive(socket, addr(2), b"a", 0).is_some());
    assert!(relay.receive(socket, addr(3), b"a", 0).is_some());
    assert!(relay.receive(socket, addr(4), b"a", 0).is_none(), "会话满");
    relay.expire(UNANSWERED_MS + 1);
    let later = UNANSWERED_MS + 2;
    assert!(relay.receive(socket, addr(4), b"a", later).is_some());
    let big = [0; 1200];
    assert!(relay.receive(socket, addr(4), &big, later).is_none());
    assert!(relay.receive(socket, addr(4), b"a", later + 1000).is_some());
}
