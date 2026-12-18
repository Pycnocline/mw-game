//! 每次命令在站点的候选副本上尝试，扣不齐三个部件就放弃整次组装。
use mw_gear::{MaterialTable, Part, Pool, Shape, Stats, ToolParts, ToolState, UNITS_PER_PART_UNIT};
use mw_runtime::sites::parse;
use std::{collections::BTreeMap, sync::OnceLock};
pub(super) fn materials() -> Result<&'static MaterialTable, String> {
    static M: OnceLock<Result<MaterialTable, String>> = OnceLock::new();
    M.get_or_init(|| mw_gear::builtin().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}
#[derive(Clone)]
pub(super) struct Forge {
    pub table: &'static MaterialTable,
    pub pool: Pool,
    pub tool: Option<ToolState>,
    pub remaining: Option<u64>,
    pub mined: u64,
}
impl Forge {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            table: materials()?,
            pool: Pool::new(),
            tool: None,
            remaining: None,
            mined: 0,
        })
    }
    pub fn stats(&self) -> Option<Stats> {
        self.tool.as_ref()?.parts.stats(self.table)
    }
    pub fn molten(&self) -> BTreeMap<String, u32> {
        self.table
            .iter()
            .filter_map(|m| {
                let n = self.pool.micro(&m.key);
                (n > 0).then(|| (m.key.clone(), n))
            })
            .collect()
    }
    pub fn command(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        if self.remaining.is_some() {
            return Err("挖掘中不能换工具或修理".into());
        }
        match (op, args) {
            ("melt", [k, n]) => {
                let units = parse::<u32>(n)?;
                if units == 0 || self.table.get(k).is_none() {
                    return Err("材料或数量无效".into());
                }
                units
                    .checked_mul(UNITS_PER_PART_UNIT)
                    .and_then(|m| m.checked_add(self.pool.micro(k)))
                    .ok_or("熔池容量超限")?;
                self.pool.melt(k, units);
            }
            ("assemble", [shape, blade, handle, binding]) => {
                if self.tool.is_some() {
                    return Err("请先取下原工具".into());
                }
                let parts = ToolParts {
                    shape: Shape::from_key(shape).ok_or("工具形状无效")?,
                    blade: blade.to_string(),
                    handle: handle.to_string(),
                    binding: binding.to_string(),
                };
                parts.stats(self.table).ok_or("材料组合无效")?;
                for (key, part) in [
                    (blade, Part::Blade),
                    (handle, Part::Handle),
                    (binding, Part::Binding),
                ] {
                    if !self.pool.cast(key, part) {
                        return Err("部件用料不足".into());
                    }
                }
                self.tool = Some(ToolState::new(parts));
            }
            ("unequip", []) => return Ok(self.tool.take().ok_or("没有工具")?.to_bytes()),
            ("mine", [level, value]) => {
                let stats = self.stats().ok_or("没有工具")?;
                let value = parse::<u32>(value)?;
                if value == 0
                    || value > u32::MAX / 1000
                    || !self.tool.as_ref().unwrap().can_mine(&stats, parse(level)?)
                {
                    return Err("无法挖掘".into());
                }
                self.remaining = Some(mw_gear::break_time_ms(value, stats.efficiency).into());
            }
            ("repair", [units]) => {
                let max = self.stats().ok_or("没有工具")?.durability;
                let tool = self.tool.as_mut().unwrap();
                let receipt = tool.repair(max, parse(units)?);
                if receipt.used == 0 {
                    return Err("工具无需修复或数量为零".into());
                }
                for _ in 0..receipt.used {
                    // 修复按单份刃部材料扣量，与一份箍件的成本相同。
                    if !self.pool.cast(&tool.parts.blade, Part::Binding) {
                        return Err("修复材料不足".into());
                    }
                }
                return Ok(receipt.used.to_le_bytes().to_vec());
            }
            _ => return Err("装备指令或参数无效".into()),
        }
        Ok(vec![])
    }
    pub fn advance(&mut self, ms: u64) {
        if let Some(left) = self.remaining {
            if ms >= left {
                let max = self.stats().unwrap().durability;
                self.tool.as_mut().unwrap().use_once(max, 1);
                self.remaining = None;
                self.mined = self.mined.saturating_add(1);
            } else {
                self.remaining = Some(left - ms);
            }
        }
    }
}
