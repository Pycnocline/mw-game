//! 开服时请路由器把端口转进来：独立线程上做，不挡开服；定时续期，关服时撤掉。

use mw_network::authority::BUILD;
use mw_portmap::{Error, Mapping, LEASE_SECONDS};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

/// 本机在局域网里的地址。只让系统选出口网卡，不发任何数据。
fn lan_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let IpAddr::V4(ip) = socket.local_addr().ok()?.ip() else {
        return None;
    };
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// 开服后告诉服主别人该填什么。
pub(super) fn announce(port: u16, automatic: bool) {
    let build = if BUILD.is_empty() { "dev" } else { BUILD };
    println!();
    println!("服务器已经开好，版本 {build}。进游戏“联机”里填：");
    println!("  这台电脑自己玩    127.0.0.1:{port}");
    if let Some(ip) = lan_ip() {
        println!("  同一个局域网的人  {ip}:{port}");
    }
    if automatic {
        println!("  外网的人          正在请路由器开端口，结果马上显示");
    } else {
        println!("  外网的人          你的公网 IP:{port}（路由器要转发这个端口，TCP 和 UDP 都要）");
    }
    println!("关服：按 Ctrl+C 或直接关掉这个窗口，存档会先写完。");
    println!();
}

/// 给服主看的结果说明。
fn report(result: Result<Option<Ipv4Addr>, &Error>, port: u16, lan: Ipv4Addr) -> String {
    let manual = format!("在路由器里把 {port} 端口（TCP 和 UDP）转发到 {lan}");
    match result {
        Ok(Some(ip)) if mw_portmap::is_public(ip) => {
            format!("路由器端口 {port} 已自动开好。外网朋友填：{ip}:{port}")
        }
        Ok(Some(ip)) => format!(
            "路由器端口开好了，但路由器拿到的地址 {ip} 不是公网地址（运营商没给公网 IP，或外面还有一层路由器），\
             外网朋友连不进来。办法：向运营商要公网 IP，或用组网工具把大家放进同一个虚拟局域网。"
        ),
        Ok(None) => format!("路由器端口 {port} 已自动开好。外网朋友填：你的公网 IP:{port}"),
        Err(Error::NoRouter) => format!(
            "没能自动开端口：路由器不支持或没开启 UPnP / NAT-PMP。\
             办法：在路由器设置里打开 UPnP 后重开本程序，或手动{manual}。"
        ),
        Err(Error::Refused(why)) => {
            format!("没能自动开端口：路由器拒绝了（{why}）。办法：手动{manual}。")
        }
    }
}

/// 正在维持中的映射。
pub(super) struct Forward {
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

fn keep(mapping: Mapping, stopped: &std::sync::mpsc::Receiver<()>) {
    let half = Duration::from_secs(u64::from(LEASE_SECONDS) / 2);
    while stopped.recv_timeout(half) == Err(RecvTimeoutError::Timeout) {
        if let Err(error) = mapping.renew() {
            eprintln!("端口映射续期失败：{error:?}");
        }
    }
    if let Err(error) = mapping.close() {
        eprintln!("撤掉端口映射失败，它会自己过期：{error:?}");
    }
}

impl Forward {
    /// 找不到局域网地址（没联网）时什么都不做。
    pub(super) fn start(port: u16) -> Option<Self> {
        let lan = lan_ip()?;
        let (stop, stopped) = channel();
        let thread = std::thread::spawn(move || match mw_portmap::open(port, lan) {
            Ok(mapping) => {
                println!("{}", report(Ok(mapping.external_ip), port, lan));
                keep(mapping, &stopped);
            }
            Err(error) => println!("{}", report(Err(&error), port, lan)),
        });
        Some(Self { stop, thread })
    }

    /// 撤掉映射并等它做完；请求都带超时，不会一直卡着。
    pub(super) fn stop(self) {
        let _ = self.stop.send(());
        let _ = self.thread.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_tells_the_host_what_to_hand_out() {
        let lan = Ipv4Addr::new(192, 168, 1, 20);
        let public = report(Ok(Some(Ipv4Addr::new(203, 0, 113, 5))), 28080, lan);
        assert!(public.contains("203.0.113.5:28080"));
        let carrier = report(Ok(Some(Ipv4Addr::new(100, 64, 3, 3))), 28080, lan);
        assert!(carrier.contains("不是公网地址"));
        let none = report(Err(&Error::NoRouter), 28080, lan);
        assert!(none.contains("UPnP") && none.contains("192.168.1.20"));
    }
}
