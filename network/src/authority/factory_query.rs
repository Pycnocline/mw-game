//! 机器窗口内容查询（`MWF1`）：客户端按票据和坐标取回服务端权威的机器窗口与工厂域修订。
//!
//! 请求为标记、32 字节票据与三个小端 `i32` 坐标，鉴权同容器查询：坐标所在区块要在该玩家的
//! 授权范围内。内容是 `mw_factory_host::MachineWindow` 的规范编码，本层只搬运字节。
//! 回复版式同容器查询：`修订 u64 · 有无 u8 · 长度 u32 · 字节`。修订是工厂域修订，与 `Factory`
//! 命令的 `expect_rev` 同一计数；该坐标没有机器（或服务端没有工厂线）时有无为 0、长度为 0，
//! 修订仍给出当前值（没有工厂线为 0）。

use super::chest_query::{encode_pos, ChestSnapshot};
use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{Context, Result};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const FACTORY_REQUEST: &[u8; 4] = b"MWF1";

/// 某坐标处机器窗口在某一工厂域修订下的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineSnapshot {
    /// 工厂域修订，`Factory` 命令的 `expect_rev` 用它。
    pub revision: u64,
    /// `MachineWindow` 的编码；该坐标没有机器时为 `None`。
    pub data: Option<Vec<u8>>,
}

impl MachineSnapshot {
    fn wire(&self) -> ChestSnapshot {
        ChestSnapshot {
            revision: self.revision,
            data: self.data.clone(),
        }
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.wire().encode()
    }

    /// 解码并拒绝超长、截断、多余字节和“无机器却带字节”。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let ChestSnapshot { revision, data } = ChestSnapshot::decode(bytes)?;
        Ok(Self { revision, data })
    }

    /// 从回复流读出一份快照。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let ChestSnapshot { revision, data } = ChestSnapshot::read_from(reader).await?;
        Ok(Self { revision, data })
    }
}

/// 在模拟线程上鉴权并读取。区块不在该玩家授权范围内一律拒绝，不区分有无机器。
pub(super) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    pos: [i32; 3],
) -> Result<MachineSnapshot> {
    let (player, _) = st
        .grants
        .authorize(ticket, super::command::chunk_of_block(&pos))
        .context("machine access denied")?;
    let locks = &st.chests.containers.locks;
    anyhow::ensure!(locks.allows(pos, player.0), "容器已上锁");
    Ok(match &st.factory {
        Some(host) => MachineSnapshot {
            revision: host.rev(),
            data: host
                .window_for(pos, |p| locks.allows(p, player.0))
                .map(|data| {
                    if let Some(row) = locks.get(pos) {
                        row.owner_window(data, player.0)
                    } else {
                        data
                    }
                }),
        },
        None => MachineSnapshot {
            revision: 0,
            data: None,
        },
    })
}

impl AuthorityService {
    pub(crate) async fn respond_factory(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = [0u8; 12];
        reader.read_exact(&mut raw).await?;
        self.check_player_access(&ticket)?;
        let pos = std::array::from_fn(|i| {
            i32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]))
        });
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::FactoryQuery { ticket, pos, reply })?;
        rx.await.context("authority stopped")??.encode()
    }
}

/// 请求体的位置编码，与容器查询相同。
pub(crate) fn request_bytes(ticket: &[u8; 32], pos: [i32; 3]) -> Vec<u8> {
    let mut req = Vec::with_capacity(FACTORY_REQUEST.len() + 44);
    req.extend_from_slice(FACTORY_REQUEST);
    req.extend_from_slice(ticket);
    req.extend_from_slice(&encode_pos(pos));
    req
}
