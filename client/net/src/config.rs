//! 远端连接配置与进服前的玩法包清单协商。

use crate::{Mode, PackRequirements, Transport, Trust};
use mw_network::authority::{AuthorityService, LiveClient};
use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;

/// 连接至实时权威服务端的配置。票据仅在内存中持有，绝不打印或落盘。
#[derive(Clone)]
pub struct RemoteConfig {
    /// 服务端套接字地址。
    pub addr: SocketAddr,
    /// 证书信任策略（私服公钥指纹固定或公网域名校验）。
    pub trust: Trust,
    /// 32 字节玩家认证票据。
    pub ticket: [u8; 32],
    /// 传输模式（自动竞速、仅 QUIC 或仅 TCP）。
    pub mode: Mode,
    /// 客户端期望与服务端完全匹配的必需玩法包清单及摘要（纯底座为空列表）。
    pub expected_packs: PackRequirements,
    /// 可选的本地纯外观资源包标识，仅随握手附带上报，差异不阻断进服。
    pub appearance_pack: Option<String>,
}

impl fmt::Debug for RemoteConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteConfig")
            .field("addr", &self.addr)
            .field("trust", &self.trust)
            .field("ticket", &"[REDACTED]")
            .field("mode", &self.mode)
            .field("expected_packs", &self.expected_packs.ordered_ids())
            .field("appearance_pack", &self.appearance_pack)
            .finish()
    }
}

/// 连本进程里权威服务的配置。票据仍要核对，权限与玩法包规则和远端一致。
#[derive(Clone)]
pub struct LocalConfig {
    /// 已经打开的权威服务，何时推进由宿主决定。
    pub service: Arc<AuthorityService>,
    /// 在服务的授权表里登记过的票据。
    pub ticket: [u8; 32],
    /// 客户端期望与服务端完全匹配的必需玩法包清单。
    pub expected_packs: PackRequirements,
}

/// 后台线程用的配置，加上按它建好、还没发过请求的客户端。
pub(crate) type Opened = (RemoteConfig, LiveClient);

impl RemoteConfig {
    pub(crate) fn open(self) -> Opened {
        let client = LiveClient::new(self.addr, self.trust.clone(), self.ticket);
        (self, client)
    }
}

impl LocalConfig {
    pub(crate) fn open(self) -> Opened {
        // 地址和信任策略只在建立网络连接时用到，进程内的会话不看这两项。
        let cfg = RemoteConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            trust: Trust::Inspect,
            ticket: self.ticket,
            mode: Mode::Auto,
            expected_packs: self.expected_packs,
            appearance_pack: None,
        };
        (cfg, LiveClient::local(self.service, self.ticket))
    }
}

/// 在进入远端世界之前向服务端请求权威必需玩法包清单（走 `MWR1` 逻辑帧，不发布在线玩家）。
pub fn negotiate_server_packs(
    cfg: &RemoteConfig,
    appearance_pack: Option<&str>,
) -> Result<(Transport, PackRequirements), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to create async runtime: {e}"))?;
    let client = LiveClient::new(cfg.addr, cfg.trust.clone(), cfg.ticket);
    rt.block_on(client.fetch_requirements(cfg.mode, appearance_pack))
        .map_err(|e| e.to_string())
}
