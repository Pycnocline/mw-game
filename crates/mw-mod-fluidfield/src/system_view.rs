//! 井口快照的构造与原地刷新。

use crate::system::PumpReading;
use crate::{FieldDiag, FieldSnapshot, Wells};

impl Wells {
    pub(crate) fn pump_readings(&self) -> Vec<PumpReading> {
        self.taps
            .iter()
            .filter_map(|(&pos, tap)| {
                let field = self.field_at(pos)?;
                Some(PumpReading {
                    pos,
                    reserve: self.ledger.reserve(&field),
                    field,
                    owed: tap.owed,
                    ready_at: tap.ready_at,
                })
            })
            .collect()
    }

    pub(crate) fn field_diags(&self) -> Vec<FieldDiag> {
        self.fields
            .values()
            .map(|f| {
                let next = self.ledger.peek(f);
                FieldDiag {
                    id: f.id,
                    fluid: f.fluid.clone(),
                    reserve: self.ledger.reserve(f),
                    initial_reserve: f.reserve,
                    next_out: next.out,
                    sustained: next.sustained,
                }
            })
            .collect()
    }

    pub(crate) fn refresh_view(&self, previous: &mut FieldSnapshot) {
        // 柱下的田只由种子和坐标决定。设备集合没变时沿用上一版的田，只刷新数值，
        // 流体名称不再每步克隆；集合变化则整表重建，结果与完整快照逐字段相同。
        let same_pumps = previous.pumps.len() == self.taps.len()
            && previous
                .pumps
                .iter()
                .zip(self.taps.keys())
                .all(|(p, &pos)| p.pos == pos);
        if same_pumps {
            for (p, tap) in previous.pumps.iter_mut().zip(self.taps.values()) {
                p.reserve = self.ledger.reserve(&p.field);
                p.owed = tap.owed;
                p.ready_at = tap.ready_at;
            }
        } else {
            previous.pumps = self.pump_readings();
        }
        let same_fields = previous.fields.len() == self.fields.len()
            && previous
                .fields
                .iter()
                .zip(self.fields.keys())
                .all(|(d, id)| d.id == *id);
        if same_fields {
            for (d, f) in previous.fields.iter_mut().zip(self.fields.values()) {
                let next = self.ledger.peek(f);
                if d.fluid != f.fluid {
                    d.fluid.clone_from(&f.fluid);
                }
                d.reserve = self.ledger.reserve(f);
                d.initial_reserve = f.reserve;
                d.next_out = next.out;
                d.sustained = next.sustained;
            }
        } else {
            previous.fields = self.field_diags();
        }
        previous.field_count = self.fields.len();
        previous.tracked_count = self.ledger.tracked_count();
        previous.total_drawn_ml = self.total_drawn_ml;
        previous.now_ms = self.now;
    }
}
