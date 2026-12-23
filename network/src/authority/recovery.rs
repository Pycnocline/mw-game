//! 只读入场基线和原号核账，沿用既有写命令及成功回执格式。

use super::land::FarLand;
use super::{
    command::MAX_CMD_LEN,
    state::{AuthorityState, SimRequest},
    AuthorityCommand, AuthorityService, CommandReceipt, LiveClient,
};
use crate::{
    dimension::{DimScope, MAX_SCOPE_BYTES},
    limits::REQUEST_DEADLINE,
    sync::SyncService,
    Mode, RequestError,
};
use anyhow::{ensure, Context, Result};
use mw_session::{Digest, OpId};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::oneshot,
    time::timeout,
};

pub(crate) const SPAWN_REQUEST: &[u8; 4] = b"MWJ1";
pub(crate) const QUERY_REQUEST: &[u8; 4] = b"MWQ1";
// 只存入会话账本，与已有的 28 字节成功回执无歧义。
pub(super) const NOT_EXECUTED: &[u8] = b"refused-v1";

/// 经鉴权的出生基线。两个编号空间各自从已见上界后分配。
#[derive(Debug, Clone, PartialEq)]
pub struct Spawn {
    /// 权威脚底中心位置。
    pub feet: [f32; 3],
    /// 每次开服更换的实例标记。
    pub instance: [u8; 16],
    /// 已使用的最高写操作号。
    pub commands: OpId,
    /// 管理命令回执账本的最高操作号，与普通编辑隔离。
    pub server_commands: OpId,
    /// 已使用的最高场景读取号。
    pub scenes: OpId,
    /// 权威端记录的玩家当前维度与 `dim_epoch`，已同时写入客户端。
    pub scope: DimScope,
    /// 服务端开放的区块范围（水平、上下半径）。范围外的区块要了也不给。
    pub view: [u8; 2],
    /// 画远处地形用的世界种子；开服关掉或这个世界给不出远景时为 `None`。
    pub land: Option<FarLand>,
    /// 服务端模拟距离上限（水平半径，区块），恒不大于 `view[0]`。
    pub sim_distance: u8,
}

/// 重验原票据、目标授权、操作号及业务体后取得的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandOutcome {
    /// 操作已执行，返回原始回执。
    Applied(CommandReceipt),
    /// 操作已封存为未执行。
    NotExecuted,
    /// 回执不可用，无法推断执行情况。
    Unknown,
}

/// 回执摘要同时绑定恢复代次、维度作用域和命令字节：同一操作号换了维度或代次就是另一个请求。
pub(super) fn command_digest(generation: u64, scope: &DimScope, raw: &[u8]) -> Digest {
    let mut input = generation.to_le_bytes().to_vec();
    scope.encode_into(&mut input);
    input.extend_from_slice(raw);
    mw_session::digest(&input)
}

pub(super) struct Query {
    ticket: [u8; 32],
    command: Option<(OpId, DimScope, Vec<u8>)>,
    reply: oneshot::Sender<Result<Vec<u8>>>,
}

impl Query {
    pub(super) fn reply(self, st: &mut AuthorityState) {
        // 登录握手：先恢复玩家上次所在的维度，再读出作用域与出生位置。
        if self.command.is_none() {
            if let Some((player, _)) = st.grants.authorize_any(&self.ticket) {
                if let Err(e) = st.restore_dimension(player, &self.ticket) {
                    let _ = self.reply.send(Err(e));
                    return;
                }
            }
        }
        // 握手的落点在玩家所在维度里找，其余查询与维度无关。
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let result = st
            .in_dim(&dim, |st| {
                if self.command.is_none() {
                    super::spawn::prepare_landing(st, &self.ticket);
                }
                self.read(st)
            })
            .and_then(|r| r);
        let _ = self.reply.send(result);
    }

    fn read(&self, st: &AuthorityState) -> Result<Vec<u8>> {
        let (player, generation) = st
            .grants
            .authorize_any(&self.ticket)
            .context("invalid ticket")?;
        let table = st.sessions.operations();
        let mut out = Vec::new();
        if let Some((op, scope, raw)) = &self.command {
            let cmd = AuthorityCommand::decode(raw)?;
            st.grants
                .authorize_cmd(&self.ticket, &cmd)
                .context("query denied")?;
            out.extend(op.0.to_le_bytes());
            out.extend(mw_session::digest(raw).0.to_le_bytes());
            match table.receipt(player, *op, command_digest(generation, scope, raw)) {
                None => out.push(0),
                Some(receipt) if receipt.head() == NOT_EXECUTED => out.push(1),
                Some(receipt) => {
                    out.push(2);
                    out.extend(CommandReceipt::decode(&receipt.to_bytes())?.encode());
                }
            }
        } else {
            let feet = if let Some(feet) = st.player_position(player) {
                feet
            } else {
                super::spawn::landing_feet(st, &self.ticket)?
            };
            for coord in feet {
                out.extend(coord.to_le_bytes());
            }
            out.extend(table.high_water(player).0.to_le_bytes());
            out.extend(
                st.srv_sessions
                    .operations()
                    .high_water(player)
                    .0
                    .to_le_bytes(),
            );
        }
        Ok(out)
    }
}

impl AuthorityService {
    pub(crate) async fn respond_read(
        &self,
        tag: &[u8; 4],
        reader: &mut (impl AsyncRead + Unpin),
        sync: Option<&SyncService>,
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("invalid ticket")?;
        let command = if tag == QUERY_REQUEST {
            let op = OpId(reader.read_u64_le().await?);
            let scope = DimScope::read(reader).await?;
            self.dims
                .admit_history(player, &scope)
                .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
            let len = reader.read_u32_le().await? as usize;
            ensure!(
                op.0 > 0 && (1..=MAX_CMD_LEN).contains(&len),
                "invalid receipt query"
            );
            let mut raw = vec![0; len];
            reader.read_exact(&mut raw).await?;
            let cmd = AuthorityCommand::decode(&raw)?;
            self.grants
                .authorize_cmd(&ticket, &cmd)
                .context("query denied")?;
            Some((op, scope, raw))
        } else {
            None
        };
        ensure!(
            reader.read(&mut [0]).await? == 0,
            "trailing read request bytes"
        );
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Read(Query {
            ticket,
            command,
            reply,
        }))?;
        let mut bytes = rx.await.context("authority stopped")??;
        if tag == SPAWN_REQUEST {
            let scenes = sync.context("sync unavailable")?.high_water(player)?;
            bytes.extend(scenes.0.to_le_bytes());
            bytes.extend(self.instance);
            bytes.extend(self.grants.view_radius());
            FarLand::encode(self.land, &mut bytes);
            self.dims.current(player).encode_into(&mut bytes);
            bytes.push(self.grants.sim_distance());
        }
        Ok(bytes)
    }
}

impl LiveClient {
    async fn read_authority(&self, mode: Mode, req: &[u8]) -> Result<Vec<u8>> {
        let (_, reply) = self.session.request(mode, req).await?;
        let mut buf = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply
                .take(70 + MAX_SCOPE_BYTES as u64)
                .read_to_end(&mut buf),
        )
        .await
        .map_err(|_| RequestError::Timeout)??;
        Ok(buf)
    }

    /// 读取当前开服实例中这个玩家的安全出生位置和操作号上界。
    pub async fn fetch_spawn(&self, mode: Mode) -> Result<Spawn> {
        let req = [SPAWN_REQUEST.as_slice(), &self.ticket].concat();
        let data = self.read_authority(mode, &req).await?;
        ensure!(data.len() > 54, "invalid spawn length");
        let (land, rest) = FarLand::decode(&data[54..])?;
        let (scope, tail) = DimScope::decode_prefix(rest)?;
        ensure!(tail.len() <= 1, "trailing spawn bytes");
        let view: [u8; 2] = data[52..54].try_into()?;
        let sim_distance = tail.first().copied().unwrap_or(view[0]).clamp(1, view[0]);
        let mut feet = [0.; 3];
        for (v, raw) in feet.iter_mut().zip(data.chunks_exact(4)) {
            *v = f32::from_le_bytes(raw.try_into()?);
            ensure!(v.is_finite() && v.abs() < 8_000_000., "invalid spawn");
        }
        self.set_scope(scope.clone());
        Ok(Spawn {
            scope,
            feet,
            commands: OpId(u64::from_le_bytes(data[12..20].try_into()?)),
            server_commands: OpId(u64::from_le_bytes(data[20..28].try_into()?)),
            scenes: OpId(u64::from_le_bytes(data[28..36].try_into()?)),
            instance: data[36..52].try_into()?,
            view,
            land,
            sim_distance,
        })
    }

    /// 只核账，不重发写请求。响应必须回显原号、摘要及有效结论。
    pub async fn query_command(
        &self,
        mode: Mode,
        op: OpId,
        cmd: &AuthorityCommand,
    ) -> Result<CommandOutcome> {
        self.query_command_in(mode, op, &self.scope(), cmd).await
    }

    /// 以命令最初提交时的作用域核对结果。玩家切维之后用它查迟到或丢失的回执。
    pub async fn query_command_in(
        &self,
        mode: Mode,
        op: OpId,
        scope: &DimScope,
        cmd: &AuthorityCommand,
    ) -> Result<CommandOutcome> {
        let raw = cmd.encode()?;
        let mut req = [QUERY_REQUEST.as_slice(), &self.ticket].concat();
        req.extend(op.0.to_le_bytes());
        scope.encode_into(&mut req);
        req.extend((raw.len() as u32).to_le_bytes());
        req.extend(&raw);
        let data = self.read_authority(mode, &req).await?;
        ensure!(
            data.len() >= 17
                && data[..8] == op.0.to_le_bytes()
                && data[8..16] == mw_session::digest(&raw).0.to_le_bytes(),
            "receipt mismatch"
        );
        match &data[16..] {
            [0] => Ok(CommandOutcome::Unknown),
            [1] => Ok(CommandOutcome::NotExecuted),
            [2, raw @ ..] => {
                let receipt = CommandReceipt::decode(raw)?;
                ensure!(
                    cmd.receipt_target_ok(receipt.chunk),
                    "receipt target mismatch"
                );
                Ok(CommandOutcome::Applied(receipt))
            }
            _ => anyhow::bail!("invalid command outcome"),
        }
    }
}
