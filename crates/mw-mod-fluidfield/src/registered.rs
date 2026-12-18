//! 保留底座显式定义田格的操作，不允许用同一田格绕过自动井口的冷却。
use crate::{Field, FieldId, Wells};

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
    /// 按方块位置排列的设备余量和下次抽取时刻。
    pub pumps: Vec<crate::PumpReading>,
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

impl Wells {
    pub(super) fn registered_command(
        &mut self,
        now_ms: u64,
        payload: &[u8],
    ) -> Result<Vec<u8>, String> {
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
                if fluid.is_empty()
                    || rate < 5
                    || reserve < rate
                    || self.fields.contains_key(&id)
                    || self
                        .taps
                        .keys()
                        .any(|&p| self.field_at(p).is_some_and(|f| f.id == id))
                {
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
                if now_ms > self.now {
                    self.ledger.advance(now_ms - self.now);
                    self.now = now_ms;
                }
                let amount = self.ledger.draw(&field);
                let reserve = self.ledger.reserve(&field);
                self.total_drawn_ml = self.total_drawn_ml.saturating_add(u64::from(amount));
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
}
