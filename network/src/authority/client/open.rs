//! 客户端怎么连上权威服务：走网络，或直接连本进程里的那个。
use super::*;
use crate::{serve::Handlers, trust::Trust};
use std::net::SocketAddr;

impl LiveClient {
    /// 构造连接至指定服务端地址、信任策略与玩家票据的客户端。
    pub fn new(addr: SocketAddr, trust: Trust, ticket: [u8; 32]) -> Self {
        Self::over(Session::new(addr, trust), ticket)
    }

    /// 直接连本进程里的权威服务。票据照常核对，权限规则与远端一致。
    pub fn local(service: Arc<crate::authority::AuthorityService>, ticket: [u8; 32]) -> Self {
        let handlers = Arc::new(Handlers::of_authority(service));
        Self::over(Session::local(handlers), ticket)
    }

    fn over(session: Session, ticket: [u8; 32]) -> Self {
        Self {
            session: Arc::new(session),
            ticket,
            outbox: Outbox::new(),
            scope: Mutex::new(DimScope::main()),
            tables: Default::default(),
        }
    }
}
