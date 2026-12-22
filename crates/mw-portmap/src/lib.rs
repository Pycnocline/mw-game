//! 请家用路由器把一个端口转给本机（UPnP IGD 或 NAT-PMP），关服时撤掉。
//!
//! 只用标准库，全部是带超时的阻塞调用，调用方自己放到独立线程上。
//! 只和本局域网内的路由器说话，不向任何外部服务查询地址。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod natpmp;
mod upnp;

use std::net::{Ipv4Addr, SocketAddrV4};

/// 映射的有效期（秒）。调用方应在过半时 [`Mapping::renew`]。
pub const LEASE_SECONDS: u32 = 3600;

/// 没开成的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// 路由器没有回应：不支持，或没开启 UPnP / NAT-PMP。
    NoRouter,
    /// 路由器回应了但没答应，带它给的说法。
    Refused(String),
}

/// 一组已开好的映射（同一端口的 TCP 与 UDP）。
#[derive(Debug)]
pub struct Mapping {
    router: Router,
    port: u16,
    local: Ipv4Addr,
    /// 路由器自己的对外地址；它没说时为 `None`。
    pub external_ip: Option<Ipv4Addr>,
}

#[derive(Debug)]
enum Router {
    Upnp(upnp::Gateway),
    NatPmp(natpmp::Gateway),
}

/// 把路由器的 `port` 转到 `local` 的同号端口。`local` 是本机在局域网里的地址。
pub fn open(port: u16, local: Ipv4Addr) -> Result<Mapping, Error> {
    let found = upnp::discover(local);
    let refused = match found.map(|gateway| gateway.add(port, local).map(|()| gateway)) {
        Some(Ok(gateway)) => {
            return Ok(Mapping {
                external_ip: gateway.external_ip(),
                router: Router::Upnp(gateway),
                port,
                local,
            })
        }
        Some(Err(error)) => Some(error),
        None => None,
    };
    // 没有回应 UPnP 的路由器可能只认 NAT-PMP；默认网关按惯例在本网段的 .1 或 .254。
    let [a, b, c, _] = local.octets();
    for last in [1, 254] {
        let gateway = natpmp::Gateway::at(SocketAddrV4::new(
            Ipv4Addr::new(a, b, c, last),
            natpmp::PORT,
        ));
        let Ok(external) = gateway.external_ip() else {
            continue;
        };
        gateway.add(port)?;
        return Ok(Mapping {
            external_ip: Some(external),
            router: Router::NatPmp(gateway),
            port,
            local,
        });
    }
    Err(refused.unwrap_or(Error::NoRouter))
}

impl Mapping {
    /// 续期。
    pub fn renew(&self) -> Result<(), Error> {
        match &self.router {
            Router::Upnp(gateway) => gateway.add(self.port, self.local),
            Router::NatPmp(gateway) => gateway.add(self.port),
        }
    }

    /// 撤掉映射。
    pub fn close(self) -> Result<(), Error> {
        match &self.router {
            Router::Upnp(gateway) => gateway.remove(self.port),
            Router::NatPmp(gateway) => gateway.remove(self.port),
        }
    }
}

/// 这个地址能不能从互联网直接连到。运营商级地址转换和私有网段都不行。
pub fn is_public(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    let carrier = a == 100 && (64..128).contains(&b);
    !(carrier
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carrier_and_private_addresses_are_not_public() {
        for ip in [
            "100.64.0.1",
            "100.127.255.1",
            "10.1.1.1",
            "192.168.1.1",
            "0.0.0.0",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["203.0.113.5", "100.128.0.1", "8.8.8.8"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
    }
}
