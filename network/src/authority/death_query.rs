//! 死亡通知查询（`MWO1`）：客户端按票据轮询自己最近一次已办完的死亡，服务端只回比 `after` 新的。
//!
//! 请求为标记、32 字节票据与 `after u64`（客户端已见过的最大死亡序号，从未见过为 0）。
//! 回复固定 26 字节：`死亡序号 u64 · 有无遗物箱 u8 · 箱坐标三个 i32 · 移入总件数 u32 · 死因 u8`，
//! 全部小端。没有比 `after` 更新的死亡时序号为 0，其余字段全 0。
//! 通知随体征分片落盘（见 `vitals_io`），重启后仍能取到；序号与体征域的死亡序号同一计数，
//! 同一序号至多通知一次内容，重复轮询得到同样的字节。

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{Context, Result};
use mw_actions::life::LifeAction;
use mw_mod_vitals::{DamageSource, Intent, Op, VitalsDomain, VitalsState};
use mw_runtime::action::Domain;
use mw_session::PlayerId;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const DEATH_REQUEST: &[u8; 4] = b"MWO1";

/// 回复的固定长度。
pub const DEATH_NOTICE_LEN: usize = 26;

/// 一次已办完的死亡：遗物箱落在哪、移入了多少件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeathNotice {
    /// 体征域的死亡序号，从 1 起。
    pub seq: u64,
    /// 遗物箱的世界坐标；没放箱（创造模式、没有物品、散落成掉落物）为 `None`。
    pub relic: Option<[i32; 3]>,
    /// 移入遗物箱的物品总件数；散落成掉落物时为 0。
    pub moved: u32,
    /// 致死来源（生物攻击不带种类）。
    pub cause: DamageSource,
}

impl DeathNotice {
    /// 没有更新的死亡。
    pub const NONE: Self = Self {
        seq: 0,
        relic: None,
        moved: 0,
        cause: DamageSource::Other,
    };

    /// 编码为 26 字节小端。
    pub fn encode(&self) -> [u8; DEATH_NOTICE_LEN] {
        let mut out = [0u8; DEATH_NOTICE_LEN];
        out[0..8].copy_from_slice(&self.seq.to_le_bytes());
        out[8] = u8::from(self.relic.is_some());
        for (i, v) in self.relic.unwrap_or([0; 3]).iter().enumerate() {
            out[9 + i * 4..13 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        out[21..25].copy_from_slice(&self.moved.to_le_bytes());
        out[25] = self.cause.code();
        out
    }

    /// 解码，拒绝长度不符、无箱却带坐标或件数的字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; DEATH_NOTICE_LEN] = bytes.try_into().context("bad death notice length")?;
        let pos: [i32; 3] = std::array::from_fn(|i| {
            i32::from_le_bytes(raw[9 + i * 4..13 + i * 4].try_into().unwrap_or([0; 4]))
        });
        let moved = u32::from_le_bytes(raw[21..25].try_into()?);
        let relic = match raw[8] {
            0 => {
                anyhow::ensure!(pos == [0; 3] && moved == 0, "absent relic carries data");
                None
            }
            1 => Some(pos),
            _ => anyhow::bail!("invalid relic flag"),
        };
        Ok(Self {
            seq: u64::from_le_bytes(raw[0..8].try_into()?),
            relic,
            moved,
            cause: DamageSource::from_code(raw[25]).context("unknown death cause")?,
        })
    }

    /// 从回复流读出一份通知。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut raw = [0u8; DEATH_NOTICE_LEN];
        reader.read_exact(&mut raw).await?;
        Self::decode(&raw)
    }
}

/// 这个动作若致死，死因是什么。`Tick` 的来源由体征域在动手前的副本上预演得出。
pub(super) fn cause_of(vitals: &VitalsState, player: u64, action: &LifeAction) -> DamageSource {
    let op = match *action {
        LifeAction::Damage { cause, .. } => return cause,
        LifeAction::Tick { dt_ms, env, .. } => Op::Tick { dt_ms, env },
        _ => return DamageSource::Other,
    };
    let intent = Intent {
        player,
        expect_rev: None,
        op,
    };
    VitalsDomain::check(vitals, &intent)
        .ok()
        .and_then(|c| c.plan.outcome.death.map(|d| d.source))
        .unwrap_or(DamageSource::Other)
}

/// 本玩家此刻的体征与饮食文本：首行 `生命 氧气毫秒`，其余是饮食记录。
pub(super) fn status(st: &AuthorityState, player: PlayerId) -> String {
    let Some(rec) = st.vitals.rec(player.0) else {
        return String::new();
    };
    let diet = st.diets.get(player.0).map(|d| d.text()).unwrap_or_default();
    format!("{} {}\n{diet}", rec.health(), rec.air_ms())
}

/// 在模拟线程上鉴权并读取：只回比 `after` 新的最近一次死亡，且玩家此刻仍是死亡状态。
/// 重生之后旧通知不再发出，重连或重启的客户端不会把已活过来的玩家当成死者。
pub(super) fn answer(st: &mut AuthorityState, player: PlayerId, after: u64) -> DeathNotice {
    st.vitals
        .notice(player.0)
        .filter(|_| st.vitals.rec(player.0).is_some_and(|r| r.is_dead()))
        .filter(|n| n.seq > after)
        .unwrap_or(DeathNotice::NONE)
}

impl AuthorityService {
    pub(crate) async fn respond_death(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut after = [0u8; 8];
        reader.read_exact(&mut after).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::DeathQuery {
            ticket,
            after: u64::from_le_bytes(after),
            reply,
        })?;
        let (notice, status) = rx.await.context("authority stopped")??;
        let mut out = notice.encode().to_vec();
        let len = u16::try_from(status.len()).context("status too long")?;
        out.extend(len.to_le_bytes());
        out.extend(status.into_bytes());
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_round_trips_and_rejects_malformed_bytes() {
        for n in [
            DeathNotice::NONE,
            DeathNotice {
                seq: 3,
                relic: Some([-4, 70, 9]),
                moved: 12,
                cause: DamageSource::Lava,
            },
            DeathNotice {
                seq: 9,
                relic: None,
                moved: 0,
                cause: DamageSource::Mob(0),
            },
        ] {
            assert_eq!(DeathNotice::decode(&n.encode()).unwrap(), n);
        }
        let mut bad = DeathNotice::NONE.encode();
        bad[8] = 2;
        assert!(DeathNotice::decode(&bad).is_err());
        let mut ghost = DeathNotice::NONE.encode();
        ghost[21] = 1;
        assert!(DeathNotice::decode(&ghost).is_err(), "无箱不得带件数");
        assert!(DeathNotice::decode(&[0; 24]).is_err());
    }
}
