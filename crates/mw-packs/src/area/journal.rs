//! 服务端用的账本副本与交接日志差量。
//!
//! 整本账带最多五条撤销记录，大型号放不进一条日志，所以日志只记这一步：剩余电量，
//! 加上新增的一条撤销记录，或“撤掉最近一条”。

use super::AreaTool;
use mw_mod_gear::host::Cell;

const RAN: u8 = 1;
const UNDID: u8 = 2;

impl AreaTool {
    /// 一份可以试做的副本，冷却时刻一起带上。
    pub fn fork(&self) -> Result<Self, String> {
        let mut copy = Self::decode(&self.encode())?;
        copy.ready_ms = self.ready_ms;
        Ok(copy)
    }

    /// 最近一条撤销记录涉及的格。
    pub fn last_cells(&self) -> Vec<Cell> {
        let last = self.gear.area_last_record();
        last.into_iter().map(|c| c.0).collect()
    }

    /// 做完一次作业（`ran` 给型号）或一次撤销（`None`）之后要记进日志的差量。
    pub fn delta(&self, ran: Option<u8>) -> Vec<u8> {
        let mut out = self.charge.to_le_bytes().to_vec();
        let Some(tier) = ran else {
            out.push(UNDID);
            return out;
        };
        out.extend([RAN, tier]);
        let record = self.gear.area_last_record();
        out.extend((record.len() as u32).to_le_bytes());
        for (cell, before, after) in record {
            for v in cell {
                out.extend(v.to_le_bytes());
            }
            out.extend(before.to_le_bytes());
            out.extend(after.to_le_bytes());
        }
        out
    }

    /// 崩溃重放：把 [`Self::delta`] 记下的那一步做到账本上。
    pub fn redo(&mut self, delta: &[u8], now_ms: u64) -> Result<(), String> {
        const BAD: &str = "建造器日志损坏";
        let (charge, rest) = delta.split_first_chunk::<8>().ok_or(BAD)?;
        match rest {
            [UNDID] => self.gear.area_pop_record(),
            [RAN, tier, body @ ..] => {
                let (count, cells) = body.split_first_chunk::<4>().ok_or(BAD)?;
                if cells.len() != u32::from_le_bytes(*count) as usize * 20 {
                    return Err(BAD.into());
                }
                let record: Vec<_> = cells
                    .chunks_exact(20)
                    .map(|c| {
                        let word = |i: usize| [c[i], c[i + 1], c[i + 2], c[i + 3]];
                        let cell = [0, 4, 8].map(|i| i32::from_le_bytes(word(i)));
                        let [before, after] = [12, 16].map(|i| u32::from_le_bytes(word(i)));
                        (cell, before, after)
                    })
                    .collect();
                self.ensure(*tier, now_ms)?;
                self.gear.area_push_record(&record);
            }
            _ => return Err(BAD.into()),
        }
        self.charge = u64::from_le_bytes(*charge);
        Ok(())
    }
}
