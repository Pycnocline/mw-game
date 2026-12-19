//! 流体田按区域分片的并行恢复与合并逻辑，仅在测试档通过 `step_shards` 启用。

use crate::FieldRecovered;
use mw_fluidfield::{Field, FieldId, Ledger};
use mw_runtime::{step_shards, Par, RegionId, Shard};
use std::collections::BTreeMap;

const HEADER_LEN: usize = 5;
const ENTRY_LEN: usize = 36;

/// 将流体田网格坐标映射到区域编号（负坐标向下取整）。
pub fn field_region(id: FieldId, shift: u32) -> RegionId {
    let shift = shift.min(8);
    RegionId {
        x: (id.x as i32) >> shift,
        z: (id.z as i32) >> shift,
    }
}

/// 单个区域内的流体田分片状态。
pub struct FieldShard {
    ledger: Ledger,
    dt_ms: u64,
    due: Vec<(Field, u32)>,
    recovered: Vec<FieldRecovered>,
}

impl FieldShard {
    /// 构建空分片并绑定本次推进时长。
    pub fn new(ledger: Ledger, dt_ms: u64, due: Vec<(Field, u32)>) -> Self {
        Self {
            ledger,
            dt_ms,
            due,
            recovered: Vec::new(),
        }
    }

    /// 只读访问本分片内的账本。
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// 取出本轮计算产出的恢复事件。
    pub fn take_recovered(&mut self) -> Vec<FieldRecovered> {
        std::mem::take(&mut self.recovered)
    }
}

impl Shard for FieldShard {
    type Msg = ();

    fn compute(&mut self, _now_ms: u64, _out: &mut Vec<(RegionId, Self::Msg)>) {
        self.ledger.advance(self.dt_ms);
        self.recovered.clear();
        for (field, old) in &self.due {
            let reserve = self.ledger.reserve(field);
            if reserve != *old {
                self.recovered.push(FieldRecovered {
                    id: field.id,
                    added: reserve - *old,
                });
            }
        }
    }

    fn apply(&mut self, _now_ms: u64, _inbox: Vec<Self::Msg>) {}
}

fn read_header(bytes: &[u8]) -> (u8, usize) {
    assert!(bytes.len() >= HEADER_LEN, "ledger header truncated");
    let version = bytes[0];
    let count = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    assert_eq!(
        bytes.len(),
        HEADER_LEN + count * ENTRY_LEN,
        "ledger length mismatch"
    );
    (version, count)
}

fn entry_id(raw: &[u8]) -> FieldId {
    let x = u64::from_le_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]) as i64;
    let z = u64::from_le_bytes([
        raw[8], raw[9], raw[10], raw[11], raw[12], raw[13], raw[14], raw[15],
    ]) as i64;
    FieldId { x, z }
}

fn encode_entries(version: u8, entries: &[&[u8]]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(HEADER_LEN + entries.len() * ENTRY_LEN);
    buf.push(version);
    buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for raw in entries {
        buf.extend_from_slice(raw);
    }
    buf
}

/// 按区域拆分账本，供测试与基准直接调用 `step_shards`。
pub fn partition_ledger(ledger: &Ledger, shift: u32, dt_ms: u64) -> BTreeMap<RegionId, FieldShard> {
    let bytes = ledger.to_bytes();
    let (version, count) = read_header(&bytes);
    let mut grouped: BTreeMap<RegionId, Vec<&[u8]>> = BTreeMap::new();
    for i in 0..count {
        let start = HEADER_LEN + i * ENTRY_LEN;
        let raw = &bytes[start..start + ENTRY_LEN];
        let rid = field_region(entry_id(raw), shift);
        grouped.entry(rid).or_default().push(raw);
    }
    grouped
        .into_iter()
        .map(|(rid, raws)| {
            let sub = Ledger::from_bytes(&encode_entries(version, &raws))
                .expect("partitioned ledger must decode");
            (rid, FieldShard::new(sub, dt_ms, Vec::new()))
        })
        .collect()
}

/// 按严格 `FieldId` 升序合并各分片账本，确保结果与串行逐字节一致。
pub fn merge_ledgers(shards: &BTreeMap<RegionId, FieldShard>) -> Ledger {
    let mut version = 1u8;
    let mut encoded: Vec<Vec<u8>> = Vec::with_capacity(shards.len());
    for shard in shards.values() {
        encoded.push(shard.ledger.to_bytes());
    }
    let mut by_id: BTreeMap<FieldId, &[u8]> = BTreeMap::new();
    for bytes in &encoded {
        let (v, count) = read_header(bytes);
        version = v;
        for i in 0..count {
            let start = HEADER_LEN + i * ENTRY_LEN;
            let raw = &bytes[start..start + ENTRY_LEN];
            by_id.insert(entry_id(raw), raw);
        }
    }
    let entries: Vec<&[u8]> = by_id.into_values().collect();
    Ledger::from_bytes(&encode_entries(version, &entries)).expect("merged ledger must decode")
}

/// 执行一轮分片恢复：拆分、并行推进、按 `FieldId` 升序合并账本与恢复事件。
pub(crate) fn step_ledger(
    ledger: &Ledger,
    shift: u32,
    now_ms: u64,
    dt_ms: u64,
    due: &[(&Field, u32)],
    par: Par<'_>,
) -> (Ledger, Vec<FieldRecovered>) {
    let mut shards = partition_ledger(ledger, shift, dt_ms);
    for (field, old) in due {
        let rid = field_region(field.id, shift);
        if let Some(shard) = shards.get_mut(&rid) {
            shard.due.push(((*field).clone(), *old));
        }
    }
    let _ = step_shards(&mut shards, now_ms, par);
    let merged = merge_ledgers(&shards);
    let mut recovered = Vec::new();
    for shard in shards.values_mut() {
        recovered.extend(shard.take_recovered());
    }
    recovered.sort_by_key(|ev| ev.id);
    (merged, recovered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_fluidfield::RECOVER_MS;

    #[test]
    fn partition_step_and_merge_match_serial() {
        let mut serial = Ledger::new();
        let fields = [
            Field {
                id: FieldId { x: -9, z: -3 },
                fluid: "crude_oil".into(),
                reserve: 1000,
                rate: 400,
            },
            Field {
                id: FieldId { x: -1, z: 0 },
                fluid: "crude_oil".into(),
                reserve: 1200,
                rate: 500,
            },
            Field {
                id: FieldId { x: 4, z: 8 },
                fluid: "light_gas".into(),
                reserve: 900,
                rate: 300,
            },
            Field {
                id: FieldId { x: 17, z: -12 },
                fluid: "water".into(),
                reserve: 1500,
                rate: 600,
            },
        ];
        for f in &fields {
            serial.draw(f);
        }
        let due: Vec<(&Field, u32)> = fields.iter().map(|f| (f, serial.reserve(f))).collect();
        let (sharded, evs) = step_ledger(
            &serial,
            2,
            RECOVER_MS * 2,
            RECOVER_MS * 2,
            &due,
            Par::serial(),
        );
        serial.advance(RECOVER_MS * 2);
        assert_eq!(sharded.to_bytes(), serial.to_bytes());
        assert_eq!(evs.len(), fields.len());
        assert!(evs.windows(2).all(|w| w[0].id < w[1].id));
    }

    #[test]
    fn field_region_floors_negative_coords() {
        assert_eq!(
            field_region(FieldId { x: -1, z: -5 }, 2),
            RegionId { x: -1, z: -2 }
        );
        assert_eq!(
            field_region(FieldId { x: 4, z: 3 }, 2),
            RegionId { x: 1, z: 0 }
        );
    }
}
