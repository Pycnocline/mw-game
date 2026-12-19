//! 流体田按区域分片的并行恢复与合并逻辑，仅在测试档通过 `step_shards` 启用。

use crate::FieldRecovered;
use mw_fluidfield::{Field, FieldId, Ledger};
use mw_runtime::{step_shards, Par, RegionId, Shard};
use std::collections::BTreeMap;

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

/// 按区域拆分账本，供测试与基准直接调用 `step_shards`。分片之间在内存里直接借出，不经编解码。
pub fn partition_ledger(ledger: &Ledger, shift: u32, dt_ms: u64) -> BTreeMap<RegionId, FieldShard> {
    ledger
        .split_by(|id| field_region(id, shift))
        .into_iter()
        .map(|(rid, sub)| (rid, FieldShard::new(sub, dt_ms, Vec::new())))
        .collect()
}

/// 按严格 `FieldId` 升序合并各分片账本，确保结果与串行逐字节一致。
pub fn merge_ledgers(shards: &BTreeMap<RegionId, FieldShard>) -> Ledger {
    Ledger::merged(shards.values().map(|s| &s.ledger))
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
