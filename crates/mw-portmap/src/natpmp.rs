//! NAT-PMP（RFC 6886）：向网关的 5351 端口发定长 UDP 报文。

use crate::{Error, LEASE_SECONDS};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

pub(crate) const PORT: u16 = 5351;
const UDP: u8 = 1;
const TCP: u8 = 2;

#[derive(Debug)]
pub(crate) struct Gateway {
    addr: SocketAddrV4,
}

impl Gateway {
    pub(crate) fn at(addr: SocketAddrV4) -> Self {
        Self { addr }
    }

    /// 发请求并等回复；回复要对得上操作码且结果为 0。
    fn ask(&self, request: &[u8], reply_len: usize) -> Result<Vec<u8>, Error> {
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(|_| Error::NoRouter)?;
        socket.connect(self.addr).map_err(|_| Error::NoRouter)?;
        for wait in [250, 500, 1000] {
            socket
                .set_read_timeout(Some(Duration::from_millis(wait)))
                .map_err(|_| Error::NoRouter)?;
            if socket.send(request).is_err() {
                return Err(Error::NoRouter);
            }
            let mut buffer = [0; 16];
            let Ok(len) = socket.recv(&mut buffer) else {
                continue;
            };
            if len < 4 || buffer[0] != 0 || buffer[1] != request[1] | 0x80 {
                continue;
            }
            let code = u16::from_be_bytes([buffer[2], buffer[3]]);
            if code != 0 || len < reply_len {
                return Err(Error::Refused(format!("NAT-PMP 错误码 {code}")));
            }
            return Ok(buffer[..len].to_vec());
        }
        Err(Error::NoRouter)
    }

    pub(crate) fn external_ip(&self) -> Result<Ipv4Addr, Error> {
        let reply = self.ask(&[0, 0], 12)?;
        Ok(Ipv4Addr::new(reply[8], reply[9], reply[10], reply[11]))
    }

    fn map(&self, op: u8, port: u16, external: u16, seconds: u32) -> Result<u16, Error> {
        let mut request = vec![0, op, 0, 0];
        request.extend(port.to_be_bytes());
        request.extend(external.to_be_bytes());
        request.extend(seconds.to_be_bytes());
        let reply = self.ask(&request, 16)?;
        Ok(u16::from_be_bytes([reply[10], reply[11]]))
    }

    pub(crate) fn add(&self, port: u16) -> Result<(), Error> {
        for op in [UDP, TCP] {
            // 路由器可能改给别的外部端口；朋友填的端口对不上，撤掉当失败。
            if self.map(op, port, port, LEASE_SECONDS)? != port {
                let _ = self.remove(port);
                return Err(Error::Refused(format!("端口 {port} 已被别的设备占用")));
            }
        }
        Ok(())
    }

    pub(crate) fn remove(&self, port: u16) -> Result<(), Error> {
        let udp = self.map(UDP, port, 0, 0);
        self.map(TCP, port, 0, 0).and(udp).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    #[test]
    fn maps_both_protocols_and_reads_the_external_address() {
        let router = UdpSocket::bind("127.0.0.1:0").unwrap();
        let SocketAddr::V4(addr) = router.local_addr().unwrap() else {
            unreachable!()
        };
        let thread = std::thread::spawn(move || {
            let mut seen = Vec::new();
            let mut buffer = [0; 16];
            for _ in 0..3 {
                let (len, from) = router.recv_from(&mut buffer).unwrap();
                let op = buffer[1];
                seen.push(op);
                let mut reply = vec![0, op | 0x80, 0, 0, 0, 0, 0, 1];
                if op == 0 {
                    reply.extend([203, 0, 113, 5]);
                } else {
                    assert_eq!(len, 12);
                    reply.extend_from_slice(&buffer[4..8]);
                    reply.extend_from_slice(&buffer[8..12]);
                }
                router.send_to(&reply, from).unwrap();
            }
            seen
        });
        let gateway = Gateway::at(addr);
        assert_eq!(gateway.external_ip(), Ok(Ipv4Addr::new(203, 0, 113, 5)));
        assert_eq!(gateway.add(28080), Ok(()));
        assert_eq!(thread.join().unwrap(), [0, UDP, TCP]);
    }
}
