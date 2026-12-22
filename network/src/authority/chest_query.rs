//! 容器内容同步查询（`MWB1`）：客户端按票据和坐标取回服务端权威的箱子内容与修订。
//!
//! 请求为标记、32 字节票据与三个小端 `i32` 坐标。鉴权先验票据与访问策略，再要求坐标所在区块
//! 在该玩家的授权范围内，与读取该区块的场景同步一致。箱子内容用 `chests` v3 编码（只含这一个容器），
//! 放置者另收 `LKW1` 前缀名单，由客户端经 `Access::window` 后再用 `Containers::decode` 解码。
//! 回复固定为 `修订 u64 · 有无 u8 · 长度 u32 · 字节`：修订是该坐标的容器修订，
//! 与 `Container` 命令的 `expect_rev` 同一计数；没有容器时有无为 0、长度为 0。该坐标是熔炉时内容是 `furnaces` v2 编码（只含这一座，燃烧状态已补算到查询时刻）。

use super::chests::ChestHost;
use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{ensure, Context, Result};
use mw_mod_containers::{Chest, Containers};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const CHEST_REQUEST: &[u8; 4] = b"MWB1";

/// 单个容器内容编码的字节上限。
pub const MAX_CHEST_BYTES: usize = 256 * 1024;

/// 某坐标处容器在某一容器修订下的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChestSnapshot {
    /// 该坐标的容器修订，`Container` 命令的 `expect_rev` 用它；从未写过为 0。
    pub revision: u64,
    /// `chests` v3 编码（只含该坐标一个容器）；弃置点只发有效记录摘要，无内容时为 `None`。
    pub data: Option<Vec<u8>>,
}

impl ChestSnapshot {
    /// 编码为规范小端字节。
    pub fn encode(&self) -> Result<Vec<u8>> {
        let data = self.data.as_deref().unwrap_or_default();
        ensure!(data.len() <= MAX_CHEST_BYTES, "chest too large");
        let mut out = Vec::with_capacity(13 + data.len());
        out.extend_from_slice(&self.revision.to_le_bytes());
        out.push(u8::from(self.data.is_some()));
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        Ok(out)
    }

    /// 解码并拒绝超长、截断、多余字节和“无容器却带字节”。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 13, "truncated chest header");
        let revision = u64::from_le_bytes(bytes[0..8].try_into()?);
        let present = match bytes[8] {
            0 => false,
            1 => true,
            _ => anyhow::bail!("invalid chest presence"),
        };
        let len = u32::from_le_bytes(bytes[9..13].try_into()?) as usize;
        ensure!(len <= MAX_CHEST_BYTES, "chest too large");
        ensure!(bytes.len() == 13 + len, "invalid chest length");
        ensure!(present || len == 0, "absent chest carries bytes");
        Ok(Self {
            revision,
            data: present.then(|| bytes[13..].to_vec()),
        })
    }

    /// 从回复流读出一份快照。长度先于分配被限制。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut header = [0u8; 13];
        reader.read_exact(&mut header).await?;
        let len = u32::from_le_bytes(header[9..13].try_into()?) as usize;
        ensure!(len <= MAX_CHEST_BYTES, "chest too large");
        let mut bytes = header.to_vec();
        bytes.resize(13 + len, 0);
        reader.read_exact(&mut bytes[13..]).await?;
        Self::decode(&bytes)
    }
}

/// 请求体：三个小端 `i32`。
pub(crate) fn encode_pos(pos: [i32; 3]) -> [u8; 12] {
    let mut out = [0u8; 12];
    for (i, v) in pos.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

fn decode_pos(raw: [u8; 12]) -> [i32; 3] {
    std::array::from_fn(|i| i32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()))
}

impl ChestHost {
    /// 读取某坐标的内容快照。熔炉先补算到 `now_ms`，内容用 `furnaces` v2 编码；
    /// 客户端按本机那一格是熔炉还是箱子选解码方式。
    pub(super) fn query(&self, pos: [i32; 3], now_ms: u64) -> Result<ChestSnapshot> {
        let revision = self.pos_rev(pos);
        let snap = self.snap_at(&[pos], now_ms);
        let items = self.lookup(pos).1;
        let data = match mw_mod_containers::ContainersRead::chest(&snap, pos) {
            Some(chest) => Some(encode_one(items, pos, chest)?),
            None => mw_mod_containers::ContainersRead::disposal(&snap, pos)
                .map(|s| s.summary(now_ms).encode()),
        };
        Ok(ChestSnapshot { revision, data })
    }
}

fn encode_one(
    items: &std::sync::Arc<mw_items::ItemRegistry>,
    pos: [i32; 3],
    chest: &Chest,
) -> Result<Vec<u8>> {
    let mut one = Containers::new(items.clone());
    one.insert(pos, chest.clone());
    let bytes = if chest.is_furnace() {
        one.encode_furnaces()
    } else {
        one.encode()
    }
    .map_err(|e| anyhow::anyhow!("encode chest: {e}"))?;
    ensure!(bytes.len() <= MAX_CHEST_BYTES, "chest too large");
    Ok(bytes)
}

/// 在模拟线程上鉴权并读取。区块不在该玩家授权范围内一律拒绝，不区分有无容器。
pub(super) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    pos: [i32; 3],
) -> Result<ChestSnapshot> {
    let [x, y, z] = pos;
    if mw_fleet::pocketed(mw_world::BlockPos::new(x, y, z)).is_some() {
        let (player, _) = st.grants.authorize_any(ticket).context("no access")?;
        super::exec_pocket::within(st, player, pos)?;
        return st.chests.query(pos, st.world.now_ms());
    }
    let (player, _) = st
        .grants
        .authorize(ticket, super::command::chunk_of_block(&pos))
        .context("chest access denied")?;
    let locks = &st.chests.containers.locks;
    ensure!(locks.allows(pos, player.0), "容器已上锁");
    let mut snap = st.chests.query(pos, st.world.now_ms())?;
    if let Some(access) = locks.get(pos) {
        snap.data = snap.data.map(|data| access.owner_window(data, player.0));
    }
    Ok(snap)
}

impl AuthorityService {
    pub(crate) async fn respond_chest(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = [0u8; 12];
        reader.read_exact(&mut raw).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::ChestQuery {
            ticket,
            pos: decode_pos(raw),
            reply,
        })?;
        rx.await.context("authority stopped")??.encode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trips_and_rejects_malformed_bytes() {
        let full = ChestSnapshot {
            revision: 4,
            data: Some(vec![3, 0, 0, 0, 0]),
        };
        let bytes = full.encode().unwrap();
        assert_eq!(ChestSnapshot::decode(&bytes).unwrap(), full);
        let none = ChestSnapshot {
            revision: 0,
            data: None,
        };
        assert_eq!(
            ChestSnapshot::decode(&none.encode().unwrap()).unwrap(),
            none
        );
        assert!(ChestSnapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(ChestSnapshot::decode(&extra).is_err());
        let mut bad = bytes.clone();
        bad[8] = 2;
        assert!(ChestSnapshot::decode(&bad).is_err());
        let mut ghost = bytes;
        ghost[8] = 0;
        assert!(ChestSnapshot::decode(&ghost).is_err(), "无容器不得带字节");
    }

    #[test]
    fn position_round_trips_through_the_request_body() {
        let pos = [-5, 70000, i32::MIN];
        assert_eq!(decode_pos(encode_pos(pos)), pos);
    }
}
