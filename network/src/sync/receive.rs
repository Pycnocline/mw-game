//! 在选定的连接上提交一次请求。所有帧都通过校验后才返回新的视图。
use super::{take, wire, Entity, Scene, MAX_REPLY, REQUEST};
use crate::{
    client::{connect, Channel},
    snapshot::Transfer,
    trust::Trust,
    Mode, Transport, DEADLINE,
};
use anyhow::{bail, ensure, Context, Result};
use mw_session::OpId;
use mw_wire::{
    apply_delta, decode_delta, decode_entities, decode_full, decode_table, open, try_seal,
    EntityOp, Kind, SessionTable, MAX_FRAME, WIRE_VERSION,
};
use mw_world::{BlockRegistry, ChunkPos};
use std::collections::BTreeMap;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

/// 经校验的不可变视图，缓存须按服务器、世界、玩家和本地方块注册表隔离。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    scene: Scene,
    tag: [u8; 32],
}
impl View {
    /// 读取已重映射的场景。
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
}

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
    /// 请求一个场景。仅当操作编号和请求内容相同时可使用另一种传输重试。
    /// 丢失缓存后使用新编号并传入空缓存即可补全。
    pub async fn fetch(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        registry: &dyn BlockRegistry,
    ) -> Result<(Transport, Transfer, View)> {
        ensure!(
            base.is_none_or(|view| view.scene.pos == pos),
            "cached chunk mismatch"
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
        let (how, view) = decode(&data, pos, base, registry)?;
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
fn next<'a>(input: &mut &'a [u8]) -> Result<(Kind, &'a [u8])> {
    let len = u32::from_le_bytes(take(input)?) as usize;
    ensure!(len <= MAX_FRAME, "oversized frame");
    let (head, rest) = input.split_at_checked(len).context("missing scene frame")?;
    *input = rest;
    let (_, kind, payload) = wire(open(head))?;
    Ok((kind, payload))
}
fn decode(
    mut bytes: &[u8],
    pos: ChunkPos,
    base: Option<&View>,
    registry: &dyn BlockRegistry,
) -> Result<(Transfer, View)> {
    let tag = take(&mut bytes)?;
    if bytes.is_empty() {
        let local = base.filter(|v| v.tag == tag).context("missing base")?;
        return Ok((Transfer::Unchanged, local.clone()));
    }
    let (kind, body) = next(&mut bytes)?;
    ensure!(kind == Kind::Table, "expected name table");
    let mut names = SessionTable::new();
    wire(names.apply(&wire(decode_table(body))?))?;
    let mapping = names.remap_to(registry);
    ensure!(mapping.missing().is_empty(), "unknown server blocks");
    let (kind, body) = next(&mut bytes)?;
    let (how, base_rev, mut scene) = match kind {
        Kind::ChunkFull => {
            let full = wire(decode_full(body, names.len(), &mapping))?;
            ensure!(full.pos == pos, "wrong scene");
            (
                Transfer::Full,
                0,
                Scene {
                    pos,
                    revision: full.rev,
                    chunk: full.chunk,
                    entities: BTreeMap::new(),
                },
            )
        }
        Kind::ChunkDelta => {
            let delta = wire(decode_delta(body, names.len()))?;
            let mut local = base.context("missing chunk base")?.scene.clone();
            ensure!(
                delta.pos == pos && local.revision == delta.base_rev,
                "chunk gap"
            );
            apply_delta(&mut local.chunk, &delta, &mapping);
            local.revision = delta.new_rev;
            (Transfer::Delta, delta.base_rev, local)
        }
        _ => bail!("expected a chunk frame"),
    };
    let (kind, body) = next(&mut bytes)?;
    ensure!(kind == Kind::Entity && bytes.is_empty(), "bad entity frame");
    let changes = wire(decode_entities(body))?;
    ensure!(
        changes.base_rev == base_rev && changes.new_rev == scene.revision,
        "scene version mismatch"
    );
    for op in changes.ops {
        match op {
            EntityOp::Spawn {
                id,
                kind,
                pos,
                data,
            } => {
                ensure!(
                    scene
                        .entities
                        .insert(id, Entity { kind, pos, data })
                        .is_none(),
                    "duplicate spawn"
                );
            }
            EntityOp::Move { id, pos } => {
                scene.entities.get_mut(&id).context("unknown mover")?.pos = pos
            }
            EntityOp::Data { id, data } => {
                scene.entities.get_mut(&id).context("unknown entity")?.data = data
            }
            EntityOp::Despawn { id } => {
                scene.entities.remove(&id).context("unknown despawn")?;
            }
        }
    }
    Ok((how, View { scene, tag }))
}
