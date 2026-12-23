//! 跨服务共享的计数器：握手、连接、在途请求。许可在 `Drop` 时归还。
use crate::limits::Limits;
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};

/// 一个远端的归并键：IPv4 按地址，IPv6 按 /64。
fn peer_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & (!0u128 << 64))),
        v4 => v4,
    }
}

#[derive(Default)]
struct State {
    handshaking: usize,
    connections: usize,
    peers: HashMap<IpAddr, (usize, usize)>,
    requests: usize,
    unauthenticated: usize,
    players: HashMap<[u8; 32], usize>,
}

/// 共享限流器。可注入多个服务，使同一玩家的在途请求跨服务合并计数。
pub struct Limiter {
    limits: Limits,
    state: Mutex<State>,
    accepted: AtomicU64,
}

impl Limiter {
    /// 按给定上限创建。
    pub fn new(limits: Limits) -> Arc<Self> {
        Arc::new(Self {
            limits,
            state: Mutex::default(),
            accepted: AtomicU64::new(0),
        })
    }

    /// 当前生效的上限。
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// 自启动以来获得连接名额的连接总数，可用来核对握手次数。
    pub fn accepted_connections(&self) -> u64 {
        self.accepted.load(Ordering::Relaxed)
    }

    /// 当前占用的在途请求名额数。名额持有到回复写完或连接断开。
    pub fn requests_in_flight(&self) -> usize {
        self.state().requests
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 申请握手名额，满了返回 `None`。
    pub(crate) fn handshake(self: &Arc<Self>) -> Option<Handshake> {
        let mut st = self.state();
        (st.handshaking < self.limits.handshaking).then(|| {
            st.handshaking += 1;
            Handshake(self.clone())
        })
    }

    /// 申请连接名额（总量与单远端），满了返回 `None`。
    pub(crate) fn connection(self: &Arc<Self>, ip: IpAddr, cap: usize) -> Option<ConnPermit> {
        let key = peer_key(ip);
        let mut st = self.state();
        let ok = st.connections < self.limits.connections.min(cap)
            && st.peers.get(&key).map_or(0, |p| p.0) < self.limits.peer_connections;
        ok.then(|| {
            self.accepted.fetch_add(1, Ordering::Relaxed);
            st.connections += 1;
            st.peers.entry(key).or_default().0 += 1;
            ConnPermit(self.clone(), key)
        })
    }

    /// 申请一个在途请求名额。`ticket` 为 `None` 时占用未鉴权池。`parked` 是扣着等变化的请求：
    /// 每名在线玩家常有一个，不占全服名额，否则名额数就成了人数上限。
    pub(crate) fn request(
        self: &Arc<Self>,
        ip: IpAddr,
        ticket: Option<[u8; 32]>,
        parked: bool,
    ) -> Option<ReqPermit> {
        let key = peer_key(ip);
        let mut st = self.state();
        let l = &self.limits;
        let parked = parked && ticket.is_some();
        let ok = (parked || st.requests < l.requests)
            && st.peers.get(&key).map_or(0, |p| p.1) < l.peer_requests
            && match &ticket {
                Some(t) => st.players.get(t).copied().unwrap_or(0) < l.player_requests,
                None => st.unauthenticated < l.unauthenticated,
            };
        ok.then(|| {
            st.requests += usize::from(!parked);
            st.peers.entry(key).or_default().1 += 1;
            match &ticket {
                Some(t) => *st.players.entry(*t).or_default() += 1,
                None => st.unauthenticated += 1,
            }
            ReqPermit(self.clone(), key, ticket, parked)
        })
    }

    fn release_peer(st: &mut State, key: IpAddr, conn: bool) {
        if let Some(p) = st.peers.get_mut(&key) {
            if conn {
                p.0 -= 1;
            } else {
                p.1 -= 1;
            }
            if *p == (0, 0) {
                st.peers.remove(&key);
            }
        }
    }
}

/// 握手名额。
pub(crate) struct Handshake(Arc<Limiter>);
impl Drop for Handshake {
    fn drop(&mut self) {
        self.0.state().handshaking -= 1;
    }
}

/// 连接名额。
pub(crate) struct ConnPermit(Arc<Limiter>, IpAddr);
impl Drop for ConnPermit {
    fn drop(&mut self) {
        let mut st = self.0.state();
        st.connections -= 1;
        Limiter::release_peer(&mut st, self.1, true);
    }
}

/// 在途请求名额。
pub(crate) struct ReqPermit(Arc<Limiter>, IpAddr, Option<[u8; 32]>, bool);
impl Drop for ReqPermit {
    fn drop(&mut self) {
        let mut st = self.0.state();
        st.requests -= usize::from(!self.3);
        Limiter::release_peer(&mut st, self.1, false);
        match self.2 {
            Some(t) => {
                if let Some(n) = st.players.get_mut(&t) {
                    *n -= 1;
                    if *n == 0 {
                        st.players.remove(&t);
                    }
                }
            }
            None => st.unauthenticated -= 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, n])
    }

    #[test]
    fn per_peer_requests_cannot_fill_the_server() {
        let l = Limiter::new(Limits::default());
        let held: Vec<_> = (0..32)
            .filter_map(|_| l.request(ip(1), None, false))
            .collect();
        assert_eq!(held.len(), 32);
        assert!(l.request(ip(1), None, false).is_none(), "peer cap");
        assert!(
            l.request(ip(2), Some([7; 32]), false).is_some(),
            "others unaffected"
        );
        drop(held);
        assert!(l.request(ip(1), None, false).is_some(), "released");
    }

    #[test]
    fn unauthenticated_pool_does_not_starve_tickets() {
        let l = Limiter::new(Limits {
            peer_requests: 1000,
            ..Limits::default()
        });
        let held: Vec<_> = (0..64)
            .filter_map(|_| l.request(ip(1), None, false))
            .collect();
        assert_eq!(held.len(), 64);
        assert!(l.request(ip(2), None, false).is_none());
        assert!(l.request(ip(2), Some([1; 32]), false).is_some());
    }

    #[test]
    fn parked_requests_leave_the_server_pool_alone() {
        let l = Limiter::new(Limits {
            requests: 1,
            ..Limits::default()
        });
        let held: Vec<_> = (0..9u8)
            .filter_map(|n| l.request(ip(n), Some([n; 32]), true))
            .collect();
        assert_eq!((held.len(), l.requests_in_flight()), (9, 0));
        let one = l.request(ip(1), Some([1; 32]), false);
        assert!(one.is_some() && l.request(ip(2), Some([2; 32]), false).is_none());
        assert!(l.request(ip(3), None, true).is_none(), "没有票据照常计数");
        drop((held, one));
        assert_eq!(l.requests_in_flight(), 0);
    }

    #[test]
    fn player_cap_and_ipv6_bucket() {
        let l = Limiter::new(Limits::default());
        let held: Vec<_> = (0..24)
            .filter_map(|_| l.request(ip(1), Some([9; 32]), false))
            .collect();
        assert_eq!(held.len(), 24);
        assert!(l.request(ip(2), Some([9; 32]), false).is_none());
        let a: IpAddr = "2001:db8::1".parse().unwrap();
        let b: IpAddr = "2001:db8::ffff".parse().unwrap();
        assert_eq!(peer_key(a), peer_key(b));
        let most = Limits::default().peer_connections;
        let conns: Vec<_> = (0..most)
            .filter_map(|_| l.connection(a, usize::MAX))
            .collect();
        assert_eq!(conns.len(), most);
        assert!(l.connection(b, usize::MAX).is_none());
    }
}
