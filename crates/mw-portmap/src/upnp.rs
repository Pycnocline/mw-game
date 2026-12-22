//! UPnP IGD：组播找路由器，读它的设备描述，再用 SOAP 增删端口映射。

mod http;

use crate::{Error, LEASE_SECONDS};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

const SEARCH: &str = "239.255.255.250:1900";
const DEVICES: [&str; 2] = [
    "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
    "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
];

/// 找到的路由器：控制接口的地址、路径和服务类型。
#[derive(Debug)]
pub(crate) struct Gateway {
    control: SocketAddrV4,
    path: String,
    service: String,
}

/// 组播询问，返回第一个给得出端口映射接口的路由器。
pub(crate) fn discover(local: Ipv4Addr) -> Option<Gateway> {
    let socket = UdpSocket::bind((local, 0)).ok()?;
    socket
        .set_read_timeout(Some(Duration::from_millis(700)))
        .ok()?;
    for device in DEVICES {
        let search = format!(
            "M-SEARCH * HTTP/1.1\r\nHOST: {SEARCH}\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {device}\r\n\r\n"
        );
        socket.send_to(search.as_bytes(), SEARCH).ok()?;
    }
    let mut buffer = [0; 2048];
    // 回应条数有限地收，局域网里别的设备乱回也不会卡住。
    for _ in 0..8 {
        let Ok((len, from)) = socket.recv_from(&mut buffer) else {
            break;
        };
        let text = String::from_utf8_lossy(&buffer[..len]);
        let Some((addr, path)) = location(&text) else {
            continue;
        };
        // 只认回应者自己、且在局域网里的描述地址。
        if from.ip() != std::net::IpAddr::V4(*addr.ip()) || crate::is_public(*addr.ip()) {
            continue;
        }
        if let Some(gateway) = Gateway::describe(addr, &path) {
            return Some(gateway);
        }
    }
    None
}

fn location(reply: &str) -> Option<(SocketAddrV4, String)> {
    let line = reply.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("location").then(|| value.trim())
    })?;
    http::split_url(line)
}

/// 取 `<name>…</name>` 之间的文字。
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = xml.split_once(&format!("<{name}>"))?;
    let (value, _) = rest.split_once(&format!("</{name}>"))?;
    Some(value.trim())
}

impl Gateway {
    /// 读设备描述，找广域网连接服务的控制地址。
    fn describe(addr: SocketAddrV4, path: &str) -> Option<Self> {
        let (status, xml) = http::get(addr, path).ok()?;
        if status != 200 {
            return None;
        }
        let block = xml.split("<service>").skip(1).find(|block| {
            tag(block, "serviceType").is_some_and(|kind| {
                kind.contains(":WANIPConnection:") || kind.contains(":WANPPPConnection:")
            })
        })?;
        let url = tag(block, "controlURL")?;
        let (control, path) = match http::split_url(url) {
            Some((control, path)) if control.ip() == addr.ip() => (control, path),
            Some(_) => return None,
            None => (addr, format!("/{}", url.trim_start_matches('/'))),
        };
        Some(Self {
            control,
            path,
            service: tag(block, "serviceType")?.to_owned(),
        })
    }

    /// 调一个动作。失败时给出路由器的错误码（拿不到就是 0）。
    fn call(&self, action: &str, arguments: &str) -> Result<String, u32> {
        let service = &self.service;
        let body = format!(
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">{arguments}</u:{action}></s:Body></s:Envelope>"
        );
        let header = format!("SOAPAction: \"{service}#{action}\"\r\n");
        match http::post(self.control, &self.path, &header, &body) {
            Ok((200, reply)) => Ok(reply),
            Ok((_, reply)) => Err(tag(&reply, "errorCode")
                .and_then(|code| code.parse().ok())
                .unwrap_or(0)),
            Err(_) => Err(0),
        }
    }

    fn map(&self, protocol: &str, port: u16, local: Ipv4Addr, seconds: u32) -> Result<(), u32> {
        let arguments = format!(
            "<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>{protocol}</NewProtocol><NewInternalPort>{port}</NewInternalPort><NewInternalClient>{local}</NewInternalClient><NewEnabled>1</NewEnabled><NewPortMappingDescription>mw-server</NewPortMappingDescription><NewLeaseDuration>{seconds}</NewLeaseDuration>"
        );
        self.call("AddPortMapping", &arguments).map(drop)
    }

    pub(crate) fn add(&self, port: u16, local: Ipv4Addr) -> Result<(), Error> {
        for protocol in ["UDP", "TCP"] {
            let done = match self.map(protocol, port, local, LEASE_SECONDS) {
                // 725：这台路由器只接受长期映射；关服时照样会撤。
                Err(725) => self.map(protocol, port, local, 0),
                other => other,
            };
            if let Err(code) = done {
                return Err(Error::Refused(match code {
                    718 => format!("端口 {port} 已经转给了别的设备"),
                    606 => "路由器不允许程序改端口映射".into(),
                    _ => format!("UPnP 错误码 {code}"),
                }));
            }
        }
        Ok(())
    }

    pub(crate) fn external_ip(&self) -> Option<Ipv4Addr> {
        let reply = self.call("GetExternalIPAddress", "").ok()?;
        tag(&reply, "NewExternalIPAddress")?.parse().ok()
    }

    pub(crate) fn remove(&self, port: u16) -> Result<(), Error> {
        let mut result = Ok(());
        for protocol in ["UDP", "TCP"] {
            let arguments = format!(
                "<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>{protocol}</NewProtocol>"
            );
            if let Err(code) = self.call("DeletePortMapping", &arguments) {
                result = Err(Error::Refused(format!("UPnP 错误码 {code}")));
            }
        }
        result
    }
}

#[cfg(test)]
mod tests;
