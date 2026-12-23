//! 只给准星信息卡用的内容：机器自带小储罐，和储能柜的电量。
//!
//! 小储罐随 [`crate::MachineWindow`] 下发；储能柜没有机器窗口，单独走一种只读编码，
//! 和机器、管件、储罐窗口一样靠首字节区分。

use crate::industry::Industry;
use crate::FactoryState;
use mw_world::BlockPos;

/// 首字节标记。
const TAG: u8 = b'E';

/// 机器自带的一个小储罐。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideTank {
    /// 是不是输出罐。
    pub output: bool,
    /// 液体登记键（不带 `base:` 前缀）；空罐为空串。
    pub fluid: String,
    /// 现量，毫升。
    pub amount: u32,
    /// 容量，毫升。
    pub capacity: u32,
}

impl Industry {
    /// `pos` 处机器的小储罐，输入在前；不是机器为空。
    pub fn side_tanks(&self, pos: BlockPos) -> Vec<SideTank> {
        let raw = self.read_machine(pos, |m| {
            let sides = [(false, &m.tanks_in), (true, &m.tanks_out)];
            let mut out = Vec::new();
            for (output, list) in sides {
                for t in list {
                    let t = t.read().unwrap_or_else(|e| e.into_inner());
                    let fluid = t.contents().map(|(f, _)| f);
                    out.push((output, fluid, t.amount(), t.capacity()));
                }
            }
            out
        });
        raw.unwrap_or_default()
            .into_iter()
            .map(|(output, fluid, amount, capacity)| SideTank {
                output,
                fluid: fluid
                    .and_then(|f| self.fluid_key(f))
                    .unwrap_or_default()
                    .to_owned(),
                amount,
                capacity,
            })
            .collect()
    }
}

/// 储能柜的电量与充放电功率。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageCard {
    /// 现存电量（毫单位）。
    pub stored: u64,
    /// 容量（毫单位）。
    pub capacity: u64,
    /// 充电功率。
    pub charge_rate: u64,
    /// 放电功率。
    pub discharge_rate: u64,
}

impl StorageCard {
    /// 这段字节是不是储能柜内容。
    pub fn is_storage(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG];
        let values = [
            self.stored,
            self.capacity,
            self.charge_rate,
            self.discharge_rate,
        ];
        out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// 解码并拒绝错误标记与长度不符。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !Self::is_storage(bytes) || bytes.len() != 33 {
            return Err("不是储能柜内容".into());
        }
        let at = |i: usize| {
            let mut v = [0; 8];
            v.copy_from_slice(&bytes[1 + i * 8..9 + i * 8]);
            u64::from_le_bytes(v)
        };
        Ok(Self {
            stored: at(0),
            capacity: at(1),
            charge_rate: at(2),
            discharge_rate: at(3),
        })
    }
}

impl FactoryState {
    /// `pos` 处储能柜的内容；那里不是储能柜为 `None`。
    pub fn storage_card(&self, pos: BlockPos) -> Option<StorageCard> {
        let s = self.industry.storage_status(pos)?;
        Some(StorageCard {
            stored: s.stored,
            capacity: s.capacity,
            charge_rate: s.charge_rate,
            discharge_rate: s.discharge_rate,
        })
    }
}
