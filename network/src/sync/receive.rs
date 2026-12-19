//! 在选定的连接上提交一次请求。所有帧都通过校验后才返回新的视图。
use super::{decode::decode, wire, MAX_REPLY, REQUEST};
use crate::{
    client::{connect, Channel},
    snapshot::Transfer,
    trust::Trust,
    Mode, Transport, DEADLINE,
};
use anyhow::{ensure, Context, Result};
use mw_session::OpId;
use mw_wire::{try_seal, Kind, WIRE_VERSION};
use mw_world::{BlockRegistry, ChunkPos};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

pub use super::decode::View;

/// 场景读取客户端。票据由宿主提供，不打印或存入磁盘。
pub struct Client {
    addr: std::net::SocketAddr,
    trust: Trust,
    ticket: [u8; 32],
}

impl Client {
    /// 设置可信服务端及宿主发放的票据。
    pub fn new(addr: std::net::SocketAddr, trust: Trust, ticket: [u8; 32]) -> Self {
        Self {
            addr,
            trust,
            ticket,
        }
    }

    /// 请求一个场景（仅按方块注册表重映射，掉落物保留远端物品槽位供 `View::drop_item_name` 查询）。
    pub async fn fetch(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
    ) -> Result<(Transport, Transfer, View)> {
        self.fetch_inner(mode, op, pos, base, registry, None).await
    }

    /// 请求一个场景，并按本机物品名称顺序重映射所有掉落物实体载荷；遇未知物品报错拒绝。
    pub async fn fetch_with_items(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
        local_items: &[String],
    ) -> Result<(Transport, Transfer, View)> {
        self.fetch_inner(mode, op, pos, base, registry, Some(local_items))
            .await
    }

    async fn fetch_inner(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
        local_items: Option<&[String]>,
    ) -> Result<(Transport, Transfer, View)> {
        ensure!(
            base.is_none_or(|view| view.scene.pos == pos),
            "cached chunk mismatch"
        );
        ensure!(
            base.is_none_or(|view| view.local_items.as_deref() == local_items),
            "cached item registry mismatch"
        );
        let mut payload = op.0.to_le_bytes().to_vec();
        for n in [pos.x, pos.y, pos.z] {
            payload.extend(n.to_le_bytes());
        }
        payload.extend(base.map_or([0; 32], |v| v.tag));
        let req = wire(try_seal(WIRE_VERSION, Kind::Request, &payload))?;
        let mut query = REQUEST.to_vec();
        query.extend(self.ticket);
        query.extend((req.len() as u32).to_le_bytes());
        query.extend(req);
        let channel = connect(self.addr, mode, self.trust.clone()).await?;
        let (transport, data) = timeout(DEADLINE, async {
            match channel {
                Channel::Quic(conn) => {
                    let (mut send, mut recv) = conn.open_bi().await?;
                    send.write_all(&query).await?;
                    send.finish()?;
                    Ok::<_, anyhow::Error>((Transport::Quic, read_reply(&mut recv).await?))
                }
                Channel::Tcp(mut stream) => {
                    stream.write_all(&query).await?;
                    stream.flush().await?;
                    Ok((Transport::Tcp, read_reply(&mut stream).await?))
                }
            }
        })
        .await
        .context("scene request timed out")??;
        let (how, view) = decode(&data, pos, base, registry, local_items)?;
        Ok((transport, how, view))
    }
}

async fn read_reply(reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let len = reader.read_u32_le().await? as usize;
    ensure!((32..=MAX_REPLY).contains(&len), "bad scene length");
    let mut data = vec![0; len];
    reader.read_exact(&mut data).await?;
    Ok(data)
}
