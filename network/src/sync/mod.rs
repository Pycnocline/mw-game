//! 只读玩家视野。一次请求在选定的加密连接上提交，票据只交宿主验证。
//! 一个操作号对应一个区块及其可见实体的同一版本。跨传输重试需保留原操作号和原缓存。
#![deny(missing_docs)]
mod actor_client;
mod actors;
mod actors_net;
mod decode;
mod publication;
mod receive;

pub use actor_client::ActorClient;
pub use actors::{delta_to_wire, ActorPublication, MAX_REPLY_BYTES};
pub(crate) use actors_net::ACTOR_REQUEST;
pub use actors_net::{sync_actors, sync_actors_with, ActorSyncService};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_session::{Admit, Config, OpId, Phase, PlayerId, Server};
use mw_wire::{Kind, MAX_FRAME};
use mw_world::ChunkPos;
pub use publication::{Entity, Publication, Scene};
pub use receive::{Client, View};
use std::{sync::Mutex, time::Instant};
use tokio::io::{AsyncRead, AsyncReadExt};

pub(crate) const REQUEST: &[u8; 4] = b"MWP1";
const MAX_REPLY: usize = 32 + 4 * (MAX_FRAME + 4);
const MAX_QUERY: usize = 80;

fn wire<T>(r: std::result::Result<T, mw_wire::WireError>) -> Result<T> {
    r.map_err(|e| anyhow!("invalid scene frame {e:?}"))
}

type Authorize = dyn Fn(&[u8; 32], ChunkPos) -> Option<(PlayerId, u64)> + Send + Sync;
type Source = dyn Fn(PlayerId, ChunkPos) -> Option<Publication> + Send + Sync;

/// 宿主验证玩家票据和当前位置的可见性。所有连接共享按玩家分开的重试回执。
pub struct SyncService {
    started: Instant,
    server: Mutex<Server>,
    authorize: Box<Authorize>,
    source: Box<Source>,
}
impl SyncService {
    /// 鉴权函数每次都须校验完整票据及读取权限，返回权威玩家号和恢复代次。
    /// 代次由宿主分配，不能从玩家自报编号推导。每个世界使用独立服务。
    /// 发布函数只读取已有的不可变场景，不能阻塞或修改世界。
    pub fn new(
        authorize: impl Fn(&[u8; 32], ChunkPos) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
        source: impl Fn(PlayerId, ChunkPos) -> Option<Publication> + Send + Sync + 'static,
    ) -> Self {
        Self {
            started: Instant::now(),
            server: Mutex::new(Server::new(Config {
                window: 16,
                ..Default::default()
            })),
            authorize: Box::new(authorize),
            source: Box::new(source),
        }
    }
    fn sessions(&self) -> Result<std::sync::MutexGuard<'_, Server>> {
        self.server
            .lock()
            .map_err(|_| anyhow!("session state unavailable"))
    }
    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let len = reader.read_u32_le().await? as usize;
        ensure!(len <= MAX_QUERY, "oversized scene request");
        let mut request = vec![0; len];
        reader.read_exact(&mut request).await?;
        let (_, kind, mut payload) = wire(mw_wire::open(&request))?;
        ensure!(
            kind == Kind::Request && payload.len() == 52,
            "invalid query"
        );
        let op = OpId(u64::from_le_bytes(take(&mut payload)?));
        let [x, y, z] = [
            take(&mut payload)?,
            take(&mut payload)?,
            take(&mut payload)?,
        ]
        .map(i32::from_le_bytes);
        let pos = ChunkPos::new(x, y, z);
        let base = take::<32>(&mut payload)?;
        let (player, generation) = (self.authorize)(&ticket, pos).context("access denied")?;
        // 校验完成后才能进入会话门禁。相同操作号不可跨代次复用。
        request.extend(generation.to_le_bytes());
        let digest = mw_session::digest(&request);
        {
            let mut sessions = self.sessions()?;
            let now = self.started.elapsed().as_millis() as u64;
            sessions.expire(player, now);
            if matches!(sessions.phase(player), Phase::Suspended { .. }) {
                sessions
                    .resume(player, generation, 0, now, 0)
                    .map_err(|_| anyhow!("resume denied"))?;
            } else {
                sessions.secure_verified(player);
                sessions
                    .authenticated(player, generation)
                    .map_err(|_| anyhow!("login denied"))?;
            }
            let outcome = match sessions.submit(player, op, digest) {
                Ok(Admit::New) => Ok(None),
                Ok(Admit::Replay(data)) => data
                    .strip_prefix(request.as_slice())
                    .map(|reply| Some(reply.to_vec()))
                    .context("operation conflict"),
                // 同一操作号还在处理：按命令标准等待原结果，这里以可重试错误返回。
                Ok(Admit::InFlight) => Err(crate::RequestError::Busy.into()),
                _ => Err(anyhow!("operation rejected")),
            };
            sessions.disconnected(player, now);
            if let Some(receipt) = outcome? {
                return Ok(receipt);
            }
        }
        // 读取已编码的只读快照不占用会话锁。失败没有副作用，可撤销在途标记。
        let publication = (self.source)(player, pos).filter(|p| p.pos() == pos);
        let Some(publication) = publication else {
            self.sessions()?.abort(player, op);
            bail!("scene not published");
        };
        let receipt = publication.reply(base);
        // 除摘要外，回放前逐字节比较完整请求和代次。回执不保存票据。
        request.extend(&receipt);
        self.sessions()?
            .commit(player, op, request)
            .map_err(|_| anyhow!("receipt unavailable"))?;
        Ok(receipt)
    }
}

fn take<const N: usize>(input: &mut &[u8]) -> Result<[u8; N]> {
    let (bytes, rest) = input.split_at_checked(N).context("truncated scene")?;
    *input = rest;
    Ok(bytes.try_into()?)
}
