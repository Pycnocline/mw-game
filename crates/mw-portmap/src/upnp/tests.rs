//! 假路由器：按顺序回应描述、添加、查外网地址和删除。

use super::*;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};

const DESCRIPTION: &str = "<root><device><serviceList><service>\
<serviceType>urn:schemas-upnp-org:service:Layer3Forwarding:1</serviceType>\
<controlURL>/nope</controlURL></service><service>\
<serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>\
<controlURL>/ctl/ip</controlURL></service></serviceList></device></root>";

fn router(replies: Vec<(u16, String)>) -> (SocketAddrV4, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let SocketAddr::V4(addr) = listener.local_addr().unwrap() else {
        unreachable!()
    };
    let thread = std::thread::spawn(move || {
        replies
            .into_iter()
            .map(|(status, body)| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                // 读到头和声明长度的正文齐了为止。
                loop {
                    let len = stream.read(&mut buffer).unwrap();
                    request.extend_from_slice(&buffer[..len]);
                    let text = String::from_utf8_lossy(&request);
                    let Some((head, rest)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let want = head
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .map_or(0, |v| v.parse().unwrap());
                    if rest.len() >= want || len == 0 {
                        break;
                    }
                }
                write!(stream, "HTTP/1.0 {status} X\r\n\r\n{body}").unwrap();
                String::from_utf8(request).unwrap()
            })
            .collect()
    });
    (addr, thread)
}

#[test]
fn adds_both_protocols_falls_back_to_permanent_and_removes() {
    let fault = "<errorCode>725</errorCode>".to_owned();
    let ip = "<NewExternalIPAddress>203.0.113.5</NewExternalIPAddress>".to_owned();
    let (addr, thread) = router(vec![
        (200, DESCRIPTION.to_owned()),
        (500, fault),
        (200, String::new()),
        (200, String::new()),
        (200, ip),
        (200, String::new()),
        (200, String::new()),
    ]);
    let gateway = Gateway::describe(addr, "/desc.xml").unwrap();
    assert_eq!(gateway.path, "/ctl/ip");
    assert_eq!(gateway.add(28080, Ipv4Addr::new(192, 168, 1, 20)), Ok(()));
    assert_eq!(gateway.external_ip(), Some(Ipv4Addr::new(203, 0, 113, 5)));
    assert_eq!(gateway.remove(28080), Ok(()));
    let requests = thread.join().unwrap();
    assert!(requests[1].contains("#AddPortMapping") && requests[1].contains(">3600<"));
    assert!(requests[2].contains("<NewLeaseDuration>0<"));
    assert!(requests[3].contains("<NewProtocol>TCP<"));
    assert!(requests[6].contains("#DeletePortMapping"));
}

#[test]
fn a_taken_port_is_reported_and_foreign_hosts_are_ignored() {
    let (addr, thread) = router(vec![
        (200, DESCRIPTION.to_owned()),
        (500, "<errorCode>718</errorCode>".to_owned()),
    ]);
    let gateway = Gateway::describe(addr, "/desc.xml").unwrap();
    let error = gateway.add(28080, Ipv4Addr::new(192, 168, 1, 20));
    assert!(matches!(error, Err(Error::Refused(text)) if text.contains("别的设备")));
    thread.join().unwrap();
    let elsewhere = DESCRIPTION.replace("/ctl/ip", "http://203.0.113.9:80/ctl");
    let (addr, thread) = router(vec![(200, elsewhere)]);
    assert!(Gateway::describe(addr, "/desc.xml").is_none());
    thread.join().unwrap();
}
