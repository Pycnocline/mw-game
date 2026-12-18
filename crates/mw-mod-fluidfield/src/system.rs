//! 地下流体田运行时系统：储量账本、产量衰减、停抽恢复与抽取事件。

use crate::FLUIDFIELD_ID;
use mw_fluidfield::{Field, FieldId, Ledger};
use mw_runtime::{Context, Reader, Stage, System, Wake, Writer};
use std::collections::BTreeMap;

/// 单次开采动作完成后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidDrawn {
    /// 被抽取的流体田网格坐标。
    pub field: FieldId,
    /// 本周期实际产出的流体量，单位毫升。
    pub amount: u32,
    /// 本次抽取后该田剩余储量，单位毫升。
    pub reserve: u32,
}

/// 单块流体田的只读状态诊断。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDiag {
    /// 田格坐标。
    pub id: FieldId,
    /// 流体名称，如 `crude_oil`。
    pub fluid: String,
    /// 当前剩余储量，单位毫升。
    pub reserve: u32,
    /// 初始满储量，单位毫升。
    pub initial_reserve: u32,
    /// 若下一周期开采预计产出的毫升数。
    pub next_out: u32,
    /// 是否已降至 20% 维持产量平台。
    pub sustained: bool,
}

/// 地下流体田系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidFieldSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 已登记流体田总数。
    pub field_count: usize,
    /// 账本中实际有抽取或恢复记录的田数。
    pub tracked_count: usize,
    /// 自开局或读档以来累计开采出的总毫升数。
    pub total_drawn_ml: u64,
    /// 全部流体田诊断，按网格坐标升序排列。
    pub fields: Vec<FieldDiag>,
}

/// 管理地下流体田开采衰减与停抽恢复的运行时系统。
#[derive(Default)]
pub struct FluidFieldSystem {
    now_ms: u64,
    total_drawn_ml: u64,
    fields: BTreeMap<FieldId, Field>,
    ledger: Ledger,
    queued: Vec<FluidDrawn>,
}

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

impl FluidFieldSystem {
    /// 构造空流体田系统。
    pub fn empty() -> Self {
        Self::default()
    }

    fn wake(&self) -> Wake {
        let recovering = self
            .fields
            .values()
            .any(|f| self.ledger.reserve(f) < f.reserve);
        if recovering || !self.queued.is_empty() {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for FluidFieldSystem {
    type Snapshot = FluidFieldSnapshot;

    fn name(&self) -> &'static str {
        FLUIDFIELD_ID
    }

    fn stage(&self) -> Stage {
        Stage::PreSim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let before = self.snapshot();
        let now = ctx.now_ms();
        if now > self.now_ms {
            self.ledger.advance(now - self.now_ms);
            self.now_ms = now;
        }
        for ev in self.queued.drain(..) {
            ctx.emit(ev);
        }
        if self.snapshot() != before {
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "流体田命令须为 UTF-8")?;
        let mut parts = text.split_ascii_whitespace();
        let op = parts.next().ok_or("流体田命令不能为空")?;
        match op {
            "field_add" => {
                let id = FieldId {
                    x: next_num(&mut parts, "fx")?,
                    z: next_num(&mut parts, "fz")?,
                };
                let fluid = parts.next().ok_or("缺少流体名称")?.to_string();
                let reserve: u32 = next_num(&mut parts, "reserve")?;
                let rate: u32 = next_num(&mut parts, "rate")?;
                ensure_end(&mut parts)?;
                if fluid.is_empty() || rate < 5 || reserve < rate || self.fields.contains_key(&id) {
                    return Err("流体田参数非法或该坐标已有流体田".into());
                }
                self.fields.insert(
                    id,
                    Field {
                        id,
                        fluid,
                        reserve,
                        rate,
                    },
                );
                Ok(Vec::new())
            }
            "draw" => {
                let id = FieldId {
                    x: next_num(&mut parts, "fx")?,
                    z: next_num(&mut parts, "fz")?,
                };
                ensure_end(&mut parts)?;
                let field = self.fields.get(&id).ok_or("指定坐标没有流体田")?.clone();
                if now_ms > self.now_ms {
                    self.ledger.advance(now_ms - self.now_ms);
                    self.now_ms = now_ms;
                }
                let amount = self.ledger.draw(&field);
                let reserve = self.ledger.reserve(&field);
                self.total_drawn_ml += u64::from(amount);
                self.queued.push(FluidDrawn {
                    field: id,
                    amount,
                    reserve,
                });
                Ok(amount.to_le_bytes().to_vec())
            }
            _ => Err(format!("未知流体田命令：{op}")),
        }
    }

    fn snapshot(&self) -> FluidFieldSnapshot {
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
        FluidFieldSnapshot {
            now_ms: self.now_ms,
            field_count: self.fields.len(),
            tracked_count: self.ledger.tracked_count(),
            total_drawn_ml: self.total_drawn_ml,
            fields,
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.now_ms)
            .u64(self.total_drawn_ml)
            .bytes(&self.ledger.to_bytes())
            .u32(self.fields.len() as u32);
        for f in self.fields.values() {
            w.u64(f.id.x as u64)
                .u64(f.id.z as u64)
                .str(&f.fluid)
                .u32(f.reserve)
                .u32(f.rate);
        }
        w.u32(self.queued.len() as u32);
        for ev in &self.queued {
            w.u64(ev.field.x as u64)
                .u64(ev.field.z as u64)
                .u32(ev.amount)
                .u32(ev.reserve);
        }
        w.finish()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的流体田系统版本 {version}"));
        }
        let mut r = Reader::new(bytes);
        let now_ms = r.u64()?;
        let total_drawn_ml = r.u64()?;
        let ledger = Ledger::from_bytes(r.bytes()?)?;
        let f_len = r.u32()? as usize;
        let mut fields = BTreeMap::new();
        for _ in 0..f_len {
            let id = FieldId {
                x: r.u64()? as i64,
                z: r.u64()? as i64,
            };
            let fluid = r.str()?.to_string();
            let reserve = r.u32()?;
            let rate = r.u32()?;
            if fluid.is_empty() || rate < 5 || reserve < rate {
                return Err("流体田存档条目非法".into());
            }
            fields.insert(
                id,
                Field {
                    id,
                    fluid,
                    reserve,
                    rate,
                },
            );
        }
        let q_len = r.u32()? as usize;
        let mut queued = Vec::with_capacity(q_len.min(256));
        for _ in 0..q_len {
            let field = FieldId {
                x: r.u64()? as i64,
                z: r.u64()? as i64,
            };
            let amount = r.u32()?;
            let reserve = r.u32()?;
            queued.push(FluidDrawn {
                field,
                amount,
                reserve,
            });
        }
        if !r.is_empty() {
            return Err("流体田存档存在多余字节".into());
        }
        Ok(Self {
            now_ms,
            total_drawn_ml,
            fields,
            ledger,
            queued,
        })
    }
}
