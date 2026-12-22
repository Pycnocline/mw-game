//! 开服端：从本机连出到中继，每个玩家会话用一个本地套接字转给游戏服务端。
use mw_relay::{encode, Agent, AgentEvent, Message, Refusal};
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// 会话多久收不到服务端的回包就关掉。
const SESSION_IDLE: Duration = Duration::from_secs(90);

type Sessions = Arc<Mutex<HashMap<u32, Arc<UdpSocket>>>>;

/// 服务端按来源地址限连接数和在途请求数。服务端在本机时，让每个会话从不同的回环地址
/// 连过去，免得所有中继来的玩家挤同一份额度。系统不让绑就退回默认地址。
fn local_socket(server: SocketAddr, session: u32) -> io::Result<UdpSocket> {
    let socket = match server {
        SocketAddr::V4(v4) if v4.ip().is_loopback() => {
            let n = session % 62_500;
            let ip = Ipv4Addr::new(127, 1, (n / 250) as u8, (n % 250) as u8 + 1);
            UdpSocket::bind((ip, 0)).or_else(|_| UdpSocket::bind("127.0.0.1:0"))?
        }
        SocketAddr::V4(_) => UdpSocket::bind("0.0.0.0:0")?,
        SocketAddr::V6(_) => UdpSocket::bind("[::]:0")?,
    };
    socket.connect(server)?;
    Ok(socket)
}

fn open(
    sessions: &Sessions,
    relay: &UdpSocket,
    server: SocketAddr,
    session: u32,
) -> io::Result<Arc<UdpSocket>> {
    let mut held = sessions.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(socket) = held.get(&session) {
        return Ok(socket.clone());
    }
    let socket = Arc::new(local_socket(server, session)?);
    socket.set_read_timeout(Some(SESSION_IDLE))?;
    held.insert(session, socket.clone());
    let (back, reader, sessions) = (relay.try_clone()?, socket.clone(), sessions.clone());
    thread::spawn(move || {
        let mut buf = vec![0; crate::BUFFER];
        while let Ok(n) = reader.recv(&mut buf) {
            let payload = &buf[..n];
            let _ = back.send(&encode(&Message::Data { session, payload }));
        }
        let mut held = sessions.lock().unwrap_or_else(|e| e.into_inner());
        held.remove(&session);
    });
    Ok(socket)
}

/// 把 `server` 上的游戏服务端挂到 `relay`，一直运行到出错。每次分到的端口变化时调用
/// `on_port`。
pub fn join(
    relay: SocketAddr,
    server: SocketAddr,
    room: [u8; 16],
    key: String,
    mut on_port: impl FnMut(u16),
) -> io::Result<()> {
    let bind = if relay.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind)?;
    socket.connect(relay)?;
    socket.set_read_timeout(Some(Duration::from_millis(200)))?;
    let mut agent = Agent::new(room, key);
    let sessions = Sessions::default();
    let (mut port, mut sent) = (None, None::<Instant>);
    let mut buf = vec![0; crate::BUFFER];
    loop {
        let every = Duration::from_secs(if port.is_some() { 10 } else { 1 });
        if sent.is_none_or(|at| at.elapsed() >= every) {
            let _ = socket.send(&agent.tick());
            sent = Some(Instant::now());
        }
        let Ok(n) = socket.recv(&mut buf) else {
            continue;
        };
        match agent.receive(&buf[..n]) {
            Some(AgentEvent::Send(data)) => {
                let _ = socket.send(&data);
            }
            Some(AgentEvent::Registered(got)) => {
                if port.replace(got) != Some(got) {
                    on_port(got);
                }
            }
            Some(AgentEvent::Refused(Refusal::Cookie)) => (port, sent) = (None, None),
            Some(AgentEvent::Refused(Refusal::Key)) => {
                return Err(io::Error::other("中继口令不对"));
            }
            Some(AgentEvent::Refused(Refusal::Full)) => {
                return Err(io::Error::other("中继房间已满"));
            }
            Some(AgentEvent::Forward { session, payload }) => {
                if let Ok(local) = open(&sessions, &socket, server, session) {
                    let _ = local.send(&payload);
                }
            }
            None => {}
        }
    }
}
