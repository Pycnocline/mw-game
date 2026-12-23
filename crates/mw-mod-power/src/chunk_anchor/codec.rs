//! 区块锚集合的二进制编解码（魔数 `MWA1`，沿用 `mw_runtime` 的 `Writer` / `Reader`）。
//!
//! 按维度名与世界坐标字典序确定性写出；读入时严格校验魔数、版本、字段不变量与尾部多余字节。

use super::types::{AnchorError, AnchorKey, AnchorState, ChunkAnchor, CHUNK_ANCHOR_VERSION};
use super::ChunkAnchors;
use mw_runtime::{Reader, Writer};
use mw_world::in_horizontal_bounds;
use std::collections::{BTreeMap, BTreeSet};

const MAGIC: &[u8; 4] = b"MWA1";
const TAG_POWERED: u8 = 0;
const TAG_GRACE: u8 = 1;
const TAG_EXPIRED: u8 = 2;
const TAG_WAITING_BUDGET: u8 = 3;

impl ChunkAnchors {
    /// 编码为带魔数与版本号的规范小端字节序列。
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(MAGIC)
            .u32(CHUNK_ANCHOR_VERSION)
            .u32(self.dim_now_ms.len() as u32);
        for (dim, &now_ms) in &self.dim_now_ms {
            w.str(dim).u64(now_ms);
        }
        w.u32(self.anchors.len() as u32);
        for anchor in self.anchors.values() {
            w.str(&anchor.dimension).pos(anchor.pos).u64(anchor.owner);
            match &anchor.state {
                AnchorState::Powered => {
                    w.u8(TAG_POWERED);
                }
                AnchorState::Grace { unpowered_since_ms } => {
                    w.u8(TAG_GRACE).u64(*unpowered_since_ms);
                }
                AnchorState::Expired => {
                    w.u8(TAG_EXPIRED);
                }
                AnchorState::WaitingBudget { reason } => {
                    w.u8(TAG_WAITING_BUDGET).str(reason);
                }
            }
            match anchor.ticket_id {
                Some(id) => {
                    w.u8(1).u64(id);
                }
                None => {
                    w.u8(0);
                }
            }
        }
        w.finish()
    }

    /// 解码区块锚集合；若魔数、版本、字段或尾部字节非法则返回错误。
    pub fn restore(bytes: &[u8]) -> Result<Self, AnchorError> {
        let mut r = Reader::new(bytes);
        let magic = r.bytes().map_err(AnchorError::Corrupt)?;
        if magic != MAGIC {
            return Err(AnchorError::Corrupt("魔数不符".into()));
        }
        let version = r.u32().map_err(AnchorError::Corrupt)?;
        if version != CHUNK_ANCHOR_VERSION {
            return Err(AnchorError::Corrupt(format!("不支持的版本号 {version}")));
        }
        let clock_count = r.u32().map_err(AnchorError::Corrupt)? as usize;
        let mut dim_now_ms = BTreeMap::new();
        for _ in 0..clock_count {
            let dim = r.str().map_err(AnchorError::Corrupt)?.to_string();
            if dim.is_empty() {
                return Err(AnchorError::Corrupt("时钟维度标识为空".into()));
            }
            let now_ms = r.u64().map_err(AnchorError::Corrupt)?;
            if dim_now_ms.insert(dim.clone(), now_ms).is_some() {
                return Err(AnchorError::Corrupt(format!("重复的维度时钟：{dim}")));
            }
        }
        let count = r.u32().map_err(AnchorError::Corrupt)? as usize;
        let mut anchors = BTreeMap::new();
        let mut seen_tickets = BTreeSet::new();
        for _ in 0..count {
            let dimension = r.str().map_err(AnchorError::Corrupt)?.to_string();
            if dimension.is_empty() {
                return Err(AnchorError::Corrupt("维度标识为空".into()));
            }
            let pos = r.pos().map_err(AnchorError::Corrupt)?;
            if !in_horizontal_bounds(i64::from(pos.x), i64::from(pos.z)) {
                return Err(AnchorError::Corrupt(format!(
                    "坐标越界：({}, {}, {})",
                    pos.x, pos.y, pos.z
                )));
            }
            let owner = r.u64().map_err(AnchorError::Corrupt)?;
            if owner == 0 {
                return Err(AnchorError::Corrupt("放置者编号不能为 0".into()));
            }
            let state = match r.u8().map_err(AnchorError::Corrupt)? {
                TAG_POWERED => AnchorState::Powered,
                TAG_GRACE => {
                    let unpowered_since_ms = r.u64().map_err(AnchorError::Corrupt)?;
                    let Some(&dim_clock) = dim_now_ms.get(&dimension) else {
                        return Err(AnchorError::Corrupt(format!(
                            "缺少维度 {dimension} 的时钟记录"
                        )));
                    };
                    if unpowered_since_ms > dim_clock {
                        return Err(AnchorError::Corrupt("断电起始时刻晚于维度存档时刻".into()));
                    }
                    AnchorState::Grace { unpowered_since_ms }
                }
                TAG_EXPIRED => AnchorState::Expired,
                TAG_WAITING_BUDGET => AnchorState::WaitingBudget {
                    reason: r.str().map_err(AnchorError::Corrupt)?.to_string(),
                },
                other => return Err(AnchorError::Corrupt(format!("未知状态标记 {other}"))),
            };
            let ticket_id = match r.u8().map_err(AnchorError::Corrupt)? {
                0 => None,
                1 => {
                    let id = r.u64().map_err(AnchorError::Corrupt)?;
                    if id == 0 {
                        return Err(AnchorError::Corrupt("加载票编号不能为 0".into()));
                    }
                    if !seen_tickets.insert((dimension.clone(), id)) {
                        return Err(AnchorError::Corrupt(format!(
                            "维度 {dimension} 存在重复的加载票编号 {id}"
                        )));
                    }
                    Some(id)
                }
                other => return Err(AnchorError::Corrupt(format!("非法票据标记 {other}"))),
            };
            validate_state_ticket(&state, ticket_id)?;
            let key = AnchorKey::new(dimension.clone(), pos);
            if anchors.contains_key(&key) {
                return Err(AnchorError::Corrupt(format!(
                    "重复的区块锚记录：{dimension} ({}, {}, {})",
                    pos.x, pos.y, pos.z
                )));
            }
            anchors.insert(
                key,
                ChunkAnchor {
                    dimension,
                    pos,
                    owner,
                    state,
                    ticket_id,
                },
            );
        }
        if !r.is_empty() {
            return Err(AnchorError::Corrupt("存档存在多余尾字节".into()));
        }
        Ok(Self {
            anchors,
            dim_now_ms,
        })
    }
}

fn validate_state_ticket(state: &AnchorState, ticket_id: Option<u64>) -> Result<(), AnchorError> {
    match (state, ticket_id) {
        (AnchorState::Powered | AnchorState::Grace { .. }, Some(_))
        | (AnchorState::Expired | AnchorState::WaitingBudget { .. }, None) => Ok(()),
        _ => Err(AnchorError::Corrupt("设备状态与关联加载票不一致".into())),
    }
}
