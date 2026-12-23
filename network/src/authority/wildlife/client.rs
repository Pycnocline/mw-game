//! 生物使用主线分区同步，环境独立读取。先处理生物撤权，即使环境读取失败也不会恢复旧镜像。
use super::{super::LiveClient, wire::LIMIT, REQUEST};
use crate::{
    limits::REQUEST_DEADLINE,
    sync::{part_encode_scoped_request, PartClient, PartRequest, MAX_REPLY_BYTES},
    Mode,
};
use anyhow::{anyhow, ensure, Context, Result};
use mw_wire::{EnvironmentSync, MAX_FRAME};
use mw_world::{environment::Environment, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};
use tokio::{io::AsyncReadExt, time::timeout};

/// 已验证的可见生物，不对外暴露会话槽位。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildActor {
    /// 生物编号。
    pub id: u64,
    /// 稳定种类名称。
    pub kind: String,
    /// 毫米坐标。
    pub pos_mm: [i32; 3],
    /// 毫米每秒速度。
    pub vel_mm_s: [i32; 3],
    /// 毫度朝向。
    pub yaw_mdeg: i32,
    /// 服务端维护的受伤序号，任何来源的伤害都会让它递增。
    pub hurt_seq: u16,
}

/// 当前授权范围合并后的完整只读视图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildlifeView {
    /// 收包序号。
    pub serial: u64,
    /// 环境修订号。
    pub revision: u64,
    /// 权威环境。
    pub env: Environment,
    /// 已收齐的生物。
    pub actors: Vec<WildActor>,
}

/// 单一入场的分区镜像和环境基线。断线或切换世界时丢弃。
pub struct WildlifeClient {
    parts: PartClient,
    interest: BTreeSet<ChunkPos>,
    env: Option<EnvironmentSync>,
    hurt_seqs: BTreeMap<u64, u16>,
    serial: u64,
}

impl Default for WildlifeClient {
    fn default() -> Self {
        Self {
            // 本层只转发稳定名称，由展示端映射到实际装配的本地种类。
            parts: PartClient::new(&Default::default()),
            interest: BTreeSet::new(),
            env: None,
            hurt_seqs: BTreeMap::new(),
            serial: 0,
        }
    }
}

impl WildlifeClient {
    /// 丢弃已经离开视野的区块和续页状态。
    pub fn retain(&mut self, positions: &BTreeSet<ChunkPos>) {
        let gone: Vec<_> = self.interest.difference(positions).copied().collect();
        for pos in gone {
            self.forget(pos);
        }
    }

    /// 移除指定区块的驻留、未完成分页和在途请求，保留已经跨区的生物。
    pub fn forget(&mut self, pos: ChunkPos) {
        if self.interest.remove(&pos) {
            self.parts.leave(pos);
            let mirror = self.parts.mirror();
            self.hurt_seqs.retain(|id, _| mirror.get(*id).is_some());
            self.serial += 1;
        }
    }

    /// 合并当前可见生物。首次取得环境前没有视图，种类名称分批到达时只显示已知名称。
    pub fn view(&self) -> Option<WildlifeView> {
        let env = self.env.as_ref()?;
        let actors = self
            .parts
            .mirror()
            .iter()
            .filter_map(|(&id, t)| {
                Some(WildActor {
                    id,
                    kind: self.parts.kind_name(t.kind_slot)?.to_owned(),
                    pos_mm: t.pose.pos_mm,
                    vel_mm_s: t.pose.vel_mm_s,
                    yaw_mdeg: t.pose.yaw_mdeg,
                    hurt_seq: self.hurt_seqs.get(&id).copied().unwrap_or(0),
                })
            })
            .collect();
        Some(WildlifeView {
            serial: self.serial,
            revision: env.revision,
            env: env.env.clone(),
            actors,
        })
    }

    pub(super) fn query(&mut self, positions: &[ChunkPos]) -> Result<PartRequest> {
        ensure!(
            positions.len() <= LIMIT
                && positions.iter().collect::<BTreeSet<_>>().len() == positions.len(),
            "invalid wildlife interest"
        );
        self.interest.extend(positions);
        Ok(self.parts.request(positions))
    }

    pub(super) fn apply(&mut self, req: &PartRequest, raw: &[u8]) -> Result<Vec<ChunkPos>> {
        let report = self.parts.apply(req, raw)?;
        if !report.current.is_empty() || !report.more.is_empty() || !report.no_access.is_empty() {
            self.serial += 1;
        }
        Ok(report.no_access)
    }

    pub(super) fn apply_environment(&mut self, raw: &[u8]) -> Result<()> {
        let (_, env) = mw_wire::open_environment(raw)
            .map_err(|e| anyhow!("invalid environment frame: {e:?}"))?;
        if self
            .env
            .as_ref()
            .is_none_or(|old| old.revision < env.revision)
        {
            self.env = Some(env);
            self.serial += 1;
        }
        Ok(())
    }

    pub(super) fn apply_hurt_seqs(&mut self, raw: &[u8]) -> Result<()> {
        let entries = mw_wire::decode_actor_hurts(raw)
            .map_err(|e| anyhow!("invalid actor hurt frame: {e:?}"))?;
        let next: BTreeMap<u64, u16> = entries.into_iter().map(|e| (e.id, e.hurt_seq)).collect();
        if self.hurt_seqs != next {
            self.hurt_seqs = next;
            self.serial += 1;
        }
        Ok(())
    }
}

impl LiveClient {
    /// 取本人眼里的村庄状态（[`mw_village::VillageState`] 的编码）。
    pub async fn fetch_village(&self, mode: Mode) -> Result<Vec<u8>> {
        let mut req = REQUEST.to_vec();
        req.extend(self.ticket);
        req.push(b'V');
        self.wildlife_reply(mode, &req, MAX_FRAME).await
    }

    /// 取本人可见区块内的近期击杀 `(seq, actor_id)`，用于客户端区分死亡与卸载。
    pub async fn fetch_deaths(&self, mode: Mode) -> Result<Vec<(u64, u64)>> {
        let mut req = REQUEST.to_vec();
        req.extend(self.ticket);
        req.push(b'D');
        let bytes = self.wildlife_reply(mode, &req, MAX_FRAME).await?;
        super::deaths::decode_deaths(&bytes)
    }

    /// 先拉取最多 64 个授权区块的 MWA2 生物增量（带当前维度作用域），随后单独请求全局的 MWE1 环境。
    /// 返回被拒绝的区块。空视野也会同步环境。
    pub async fn fetch_wildlife(
        &self,
        mode: Mode,
        client: &mut WildlifeClient,
        positions: &[ChunkPos],
    ) -> Result<Vec<ChunkPos>> {
        let req = client.query(positions)?;
        let scope = self.scope();
        let actors = part_encode_scoped_request(&self.ticket, &scope, req.have_table, &req.items);
        let bytes = self.wildlife_reply(mode, &actors, MAX_REPLY_BYTES).await?;
        // 迟到的旧维度生物不得进入新维度的镜像：在应用之前核对作用域。
        self.ensure_current(&scope)?;
        let denied = client.apply(&req, &bytes)?;
        let mut env = REQUEST.to_vec();
        env.extend(self.ticket);
        let bytes = self.wildlife_reply(mode, &env, MAX_FRAME).await?;
        client.apply_environment(&bytes)?;
        let mut hurt = REQUEST.to_vec();
        hurt.extend(self.ticket);
        hurt.push(b'H');
        let bytes = self.wildlife_reply(mode, &hurt, MAX_REPLY_BYTES).await?;
        self.ensure_current(&scope)?;
        client.apply_hurt_seqs(&bytes)?;
        Ok(denied)
    }

    async fn wildlife_reply(&self, mode: Mode, query: &[u8], limit: usize) -> Result<Vec<u8>> {
        let (_, reply) = self.session.request(mode, query).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(limit as u64 + 1).read_to_end(&mut bytes),
        )
        .await
        .context("wildlife request timed out")??;
        ensure!(bytes.len() <= limit, "oversized wildlife reply");
        Ok(bytes)
    }
}
