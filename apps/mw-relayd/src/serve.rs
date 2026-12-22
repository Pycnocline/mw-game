//! 中继端：每个套接字一个读线程，状态机在一个线程里串行处理。
use mw_relay::{Relay, RelayConfig, CONTROL};
use std::{
    io,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};

/// 读线程到处理线程的队列长度；满了就丢包，和网络拥塞一样。
const QUEUE: usize = 1024;

/// 绑定控制端口 `control` 和设置里的房间端口，一直转发到出错。
pub fn serve(ip: IpAddr, control: u16, config: RelayConfig) -> io::Result<()> {
    let ports = std::iter::once(control)
        .chain((0..config.rooms).map(|i| config.base_port.wrapping_add(i as u16)));
    let mut relay = Relay::new(config.clone()).map_err(io::Error::other)?;
    let (tx, rx) = mpsc::sync_channel::<(usize, SocketAddr, Vec<u8>)>(QUEUE);
    let mut sockets = Vec::new();
    for (index, port) in ports.enumerate() {
        let socket = Arc::new(UdpSocket::bind((ip, port))?);
        let (reader, tx) = (socket.clone(), tx.clone());
        sockets.push(socket);
        thread::spawn(move || {
            let mut buf = vec![0; crate::BUFFER];
            loop {
                // 对端端口关闭引起的错误不影响别人，接着读。
                let Ok((n, from)) = reader.recv_from(&mut buf) else {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                };
                let full = tx.try_send((index, from, buf[..n].to_vec()));
                if matches!(full, Err(mpsc::TrySendError::Disconnected(_))) {
                    return;
                }
            }
        });
    }
    println!(
        "中继已启动：控制端口 {control}，房间端口 {} 起共 {} 个（UDP）",
        config.base_port, config.rooms
    );
    let start = Instant::now();
    let mut swept = 0;
    loop {
        let got = rx.recv_timeout(Duration::from_secs(1));
        let now = start.elapsed().as_millis() as u64;
        if now.saturating_sub(swept) >= 1000 {
            relay.expire(now);
            swept = now;
        }
        if let Ok((index, from, data)) = got {
            if let Some(out) = relay.receive(index, from, &data, now) {
                debug_assert!(index == CONTROL || out.socket == CONTROL);
                let _ = sockets[out.socket].send_to(&out.data, out.to);
            }
        }
    }
}
