//! 库网终端内容查询（`MWN1`）：客户端按票据和终端坐标取回库存与订单。
//!
//! 请求版式与容器查询相同；回复也沿用它（修订暂记 0，库网的写命令接入后启用）。
//! 内容是 `mw_vault_host::TerminalView` 的编码；那里不是在线终端或够不着时为无内容。

use super::chest_query::{encode_pos, ChestSnapshot};
use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{Context, Result};
use mw_vault_host::{PlanAsk, TerminalView};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const VAULT_REQUEST: &[u8; 4] = b"MWN1";

/// 一次终端查询的回复。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultSnapshot {
    /// 终端内容；那里不是可用的终端时为 `None`。
    pub view: Option<TerminalView>,
}

impl VaultSnapshot {
    fn encode(&self) -> Result<Vec<u8>> {
        ChestSnapshot {
            revision: 0,
            data: self.view.as_ref().map(TerminalView::encode),
        }
        .encode()
    }

    /// 从回复流读出。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let data = ChestSnapshot::read_from(reader).await?.data;
        let view = data
            .map(|d| TerminalView::decode(&d).map_err(anyhow::Error::msg))
            .transpose()?;
        Ok(Self { view })
    }
}

/// 排给模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    pos: [i32; 3],
    plan: Option<PlanAsk>,
    reply: oneshot::Sender<Result<VaultSnapshot>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, self.pos, self.plan))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

/// 在模拟线程上鉴权并读取：要求坐标所在区块已授权、容器锁放行、且在触达距离内。
fn answer(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    pos: [i32; 3],
    plan: Option<PlanAsk>,
) -> Result<VaultSnapshot> {
    let (player, _) = st
        .grants
        .authorize(ticket, super::command::chunk_of_block(&pos))
        .context("vault access denied")?;
    anyhow::ensure!(
        st.chests.containers.locks.allows(pos, player.0),
        "容器已上锁"
    );
    if !super::vault_reach::reaches(st, player, pos) {
        return Ok(VaultSnapshot { view: None });
    }
    super::vault_reach::dock(st, player, pos);
    let chests = &mut st.chests.containers;
    let view = st.factory.as_mut().and_then(|f| {
        let external = f.vault_external(pos, chests).1;
        f.vault_view_with(pos, plan, &external)
    });
    Ok(VaultSnapshot { view })
}

impl AuthorityService {
    pub(crate) async fn respond_vault(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = [0u8; 12];
        reader.read_exact(&mut raw).await?;
        let len = reader.read_u32_le().await? as usize;
        anyhow::ensure!(len <= PlanAsk::MAX_BYTES, "计划请求过长");
        let mut ask = vec![0u8; len];
        reader.read_exact(&mut ask).await?;
        let plan = (len > 0)
            .then(|| PlanAsk::decode(&ask).map_err(anyhow::Error::msg))
            .transpose()?;
        self.check_player_access(&ticket)?;
        let pos = std::array::from_fn(|i| {
            i32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]))
        });
        let (reply, rx) = oneshot::channel();
        let query = Query {
            ticket,
            pos,
            plan,
            reply,
        };
        self.queue.request(SimRequest::VaultQuery(query))?;
        rx.await.context("authority stopped")??.encode()
    }
}

/// 请求体：标记、票据、坐标，以及可选的计划请求（长度为零表示不要）。
pub(crate) fn request_bytes(ticket: &[u8; 32], pos: [i32; 3], plan: Option<&PlanAsk>) -> Vec<u8> {
    let mut req = Vec::with_capacity(VAULT_REQUEST.len() + 44);
    req.extend_from_slice(VAULT_REQUEST);
    req.extend_from_slice(ticket);
    req.extend_from_slice(&encode_pos(pos));
    let ask = plan.map(PlanAsk::encode).unwrap_or_default();
    req.extend_from_slice(&(ask.len() as u32).to_le_bytes());
    req.extend_from_slice(&ask);
    req
}
