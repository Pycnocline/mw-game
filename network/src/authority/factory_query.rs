//! 机器窗口内容查询（`MWF1`）：客户端按票据和坐标取回服务端权威的机器窗口与工厂域修订。
//!
//! 请求为标记、32 字节票据与三个小端 `i32` 坐标。实体窗口要求区块授权，手持袋窗口
//! 以票据和玩家手持格为准。回复携带对应工厂窗口的规范编码。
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

/// 玩家脚底位置：在线的取实时位置，否则取存下的。
pub(super) fn feet_of(st: &AuthorityState, player: mw_session::PlayerId) -> Option<[f32; 3]> {
    st.player_position(player).or_else(|| {
        let core = st.players.state.core(player.0);
        core.map(|p| p.pose.pos.map(|v| v as f32))
    })
}

// 实体箱只能在近处查看。直接借用地形快照做短射线检查，无需复制区块或玩家背包。
pub(super) fn in_reach(st: &AuthorityState, player: mw_session::PlayerId, pos: [i32; 3]) -> bool {
    use super::terrain::{TerrainSnapshot, TERRAIN_ID};
    let Some(feet) = feet_of(st, player) else {
        return false;
    };
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    mw_actions::factory::check_frequency_chest(feet, pos, &|[x, y, z]| {
        let p = mw_world::BlockPos::new(x, y, z);
        let Some(chunk) = terrain.chunks.get(&p.chunk()) else {
            return Vec::new();
        };
        let id = chunk.get(p.local());
        if [x, y, z] == pos && st.block_table.is_solid(id) {
            return vec![mw_world::state::Aabb::FULL];
        }
        let view = super::presence::TerrainView(&terrain.chunks);
        st.block_table.sight_at(&view, p)
    })
    .is_ok()
}

/// 在模拟线程上鉴权并读取。实体窗口要求区块授权，手持入口要求有效票据和权威手持物。
pub(super) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    pos: [i32; 3],
) -> Result<MachineSnapshot> {
    let held = pos == mw_mod_factory::frequency::HAND;
    let [x, y, z] = pos;
    if !held && mw_fleet::pocketed(mw_world::BlockPos::new(x, y, z)).is_some() {
        let (player, _) = st.grants.authorize_any(ticket).context("no access")?;
        super::exec_pocket::within(st, player, pos)?;
        let host = st.factory.as_ref();
        return Ok(MachineSnapshot {
            revision: host.map_or(0, |h| h.rev()),
            data: host.and_then(|h| h.window_for(pos, |_| true)),
        });
    }
    let (player, _) = if held {
        st.grants.authorize_any(ticket)
    } else {
        st.grants
            .authorize(ticket, super::command::chunk_of_block(&pos))
    }
    .context("machine access denied")?;
    let locks = &st.chests.containers.locks;
    anyhow::ensure!(locks.allows(pos, player.0), "容器已上锁");
    // 砂床窗口借机器查询走一趟。
    if let Some(data) =
        super::hand_use::casting::window(st, pos).filter(|_| in_reach(st, player, pos))
    {
        return Ok(MachineSnapshot {
            revision: st.factory.as_ref().map_or(0, |h| h.rev()),
            data: Some(data),
        });
    }
    Ok(match &st.factory {
        Some(host) => MachineSnapshot {
            revision: host.rev(),
            data: if held || host.is_frequency_chest(&st.world, pos) {
                if held {
                    let hand = st
                        .players
                        .state
                        .core(player.0)
                        .and_then(|p| p.active().held())
                        .and_then(|s| {
                            mw_factory_host::frequency::held_pouch(st.players.registry(), s)
                        });
                    host.frequency_data(pos, player.0, st.world.now_ms(), hand)
                } else if in_reach(st, player, pos) {
                    host.frequency_data(pos, player.0, st.world.now_ms(), None)
                } else {
                    None
                }
            } else {
                let data = host
                    .window_for(pos, |p| locks.allows(p, player.0))
                    .map(|data| {
                        if let Some(row) = locks.get(pos) {
                            row.owner_window(data, player.0)
                        } else {
                            data
                        }
                    });
                host.with_covers(pos, data)
            },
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
