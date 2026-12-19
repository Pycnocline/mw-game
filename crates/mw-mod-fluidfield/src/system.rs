//! 调度器只在储量将发生变化时唤醒。设备冷却按命令时刻即时判断。

use crate::{FieldDiag, FieldSnapshot, FluidDrawn, Wells, CYCLE_MS, FLUIDFIELD_ID};
use mw_fluidfield::{Field, FieldId, RECOVER_MS};
use mw_runtime::{Context, System, Wake};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 某块田在停抽后恢复了储量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldRecovered {
    /// 田格编号，一个田格可有多个井口。
    pub id: FieldId,
    /// 新增储量，毫升。
    pub added: u32,
}

/// 单个抽取设备的观察值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PumpReading {
    /// 设备方块坐标。
    pub pos: BlockPos,
    /// 田的初始参数、编号和流体名称。
    pub field: Field,
    /// 共享储量，毫升。
    pub reserve: u32,
    /// 设备中已扣未领的量，毫升。
    pub owed: u32,
    /// 最早可重新抽取的绝对游戏毫秒。
    pub ready_at: u64,
}

impl System for Wells {
    type Snapshot = FieldSnapshot;

    fn name(&self) -> &'static str {
        FLUIDFIELD_ID
    }

    fn stage(&self) -> mw_runtime::Stage {
        mw_runtime::Stage::PreSim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn writes(&self) -> &[&'static str] {
        &["base:field_reserves"]
    }

    fn wake_after_command(&self, now_ms: u64) -> Option<Wake> {
        if self.fields.is_empty() {
            now_ms.checked_add(1).map(Wake::At)
        } else {
            Some(Wake::EveryTick)
        }
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for event in self.queued.drain(..) {
            ctx.emit(event);
        }
        if !self.fields.is_empty() {
            if ctx.now_ms() > self.now {
                let now = ctx.now_ms();
                let dt = now - self.now;
                if let Some(shift) = self.shard_shift {
                    let capped_dt = dt.min(u64::MAX - self.now);
                    self.now += capped_dt;
                    let (ledger, _) = crate::shard::step_ledger(
                        &self.ledger,
                        shift,
                        now,
                        capped_dt.min(100 * RECOVER_MS),
                        &[],
                        ctx.par(),
                    );
                    self.ledger = ledger;
                } else {
                    self.advance(dt);
                }
                ctx.changed();
            }
            let recovering = self
                .fields
                .values()
                .any(|f| self.ledger.reserve(f) < f.reserve)
                || self.taps.keys().any(|&p| {
                    self.field_at(p)
                        .is_some_and(|f| self.ledger.reserve(&f) < f.reserve)
                });
            return if recovering {
                Wake::EveryTick
            } else {
                Wake::Idle
            };
        }
        // 同田最后一口井抽取时重置停抽计时，一块田每次只通知一次。
        let mut fields = BTreeMap::new();
        for (&pos, tap) in &self.taps {
            if let Some(f) = self.field_at(pos) {
                let last = tap.ready_at - CYCLE_MS;
                let row = fields.entry(f.id).or_insert((f, last));
                row.1 = row.1.max(last);
            }
        }
        let now = ctx.now_ms();
        let mut next = None;
        let mut due = Vec::new();
        for (f, last) in fields.values() {
            let old = self.ledger.reserve(f);
            if old == f.reserve {
                continue;
            }
            let Some(when) = self
                .now
                .checked_add(RECOVER_MS - (self.now - last) % RECOVER_MS)
            else {
                continue;
            };
            if when <= now {
                due.push((f, old));
            } else {
                next = Some(next.unwrap_or(when).min(when));
            }
        }
        if !due.is_empty() {
            let dt = now - self.now;
            if let Some(shift) = self.shard_shift {
                let capped_dt = dt.min(u64::MAX - self.now);
                self.now += capped_dt;
                let (ledger, recovered) = crate::shard::step_ledger(
                    &self.ledger,
                    shift,
                    now,
                    capped_dt.min(100 * RECOVER_MS),
                    &due,
                    ctx.par(),
                );
                self.ledger = ledger;
                for ev in recovered {
                    ctx.emit(ev);
                    ctx.changed();
                }
                for (f, _) in due {
                    if self.ledger.reserve(f) < f.reserve {
                        if let Some(when) = now.checked_add(RECOVER_MS) {
                            next = Some(next.unwrap_or(when).min(when));
                        }
                    }
                }
            } else {
                self.advance(dt);
                for (f, old) in due {
                    let reserve = self.ledger.reserve(f);
                    if reserve != old {
                        ctx.emit(FieldRecovered {
                            id: f.id,
                            added: reserve - old,
                        });
                        ctx.changed();
                    }
                    if reserve < f.reserve {
                        if let Some(when) = now.checked_add(RECOVER_MS) {
                            next = Some(next.unwrap_or(when).min(when));
                        }
                    }
                }
            }
        }
        next.map_or(Wake::Idle, Wake::At)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "井口命令编码无效")?;
        if text.split_ascii_whitespace().count() != 6
            || text.split_ascii_whitespace().next() == Some("field_add")
        {
            return self.registered_command(now_ms, payload);
        }
        let mut it = text.split_ascii_whitespace();
        if it.next() != Some("draw") {
            return Err("井口只接受 draw 命令".into());
        }
        let mut coord = || it.next().and_then(|s| s.parse().ok()).ok_or("井口坐标无效");
        let pos = BlockPos::new(coord()?, coord()?, coord()?);
        let fluid = it.next().ok_or("缺少流体名")?;
        let wanted = it
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("井口抽取量无效")?;
        let field = self.field_at(pos).ok_or("井口下没有田")?;
        if self.fields.contains_key(&field.id)
            || it.next().is_some()
            || field.fluid != fluid
            || wanted == 0
        {
            return Err("抽取参数与田不匹配".into());
        }
        let dt = now_ms.checked_sub(self.now).ok_or("抽取时间倒退")?;
        if self
            .taps
            .get(&pos)
            .is_some_and(|t| t.owed == 0 && t.ready_at > now_ms)
        {
            return Err("井口尚未冷却".into());
        }
        now_ms.checked_add(CYCLE_MS).ok_or("抽取时间越界")?;
        self.advance(dt);
        let amount = self.extract(pos, &field, wanted);
        self.total_drawn_ml = self.total_drawn_ml.saturating_add(u64::from(amount));
        self.queued.push(FluidDrawn {
            field: field.id,
            amount,
            reserve: self.ledger.reserve(&field),
        });
        Ok(amount.to_le_bytes().to_vec())
    }

    fn snapshot(&self) -> FieldSnapshot {
        let pumps = self
            .taps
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
            .collect();
        let fields = self
            .fields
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
            .collect();
        FieldSnapshot {
            pumps,
            fields,
            field_count: self.fields.len(),
            tracked_count: self.ledger.tracked_count(),
            total_drawn_ml: self.total_drawn_ml,
            now_ms: self.now,
        }
    }

    fn save(&self) -> Vec<u8> {
        Wells::save(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("井口域版本未知".into());
        }
        let mut next = self.decode(bytes)?;
        next.shard_shift = self.shard_shift;
        Ok(next)
    }
}
