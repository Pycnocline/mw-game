//! 机柜窗口的内容与字节格式。

use super::{count, text, MAX_PARTS};
use mw_save::{Reader, Writer};

/// 一个整柜。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCabinet {
    /// 自下而上的插槽，每个是部件的物品登记键；空槽为空列表。
    pub slots: Vec<Vec<Option<String>>>,
    /// 给库网的算力。
    pub units: u32,
    /// 订单调度位。
    pub order_slots: u32,
    /// 耗电。
    pub power: u32,
}

impl RemoteCabinet {
    pub(super) fn write(&self, w: &mut Writer) {
        w.u32(3)
            .u32(self.units)
            .u32(self.order_slots)
            .u32(self.power);
        w.u32(self.slots.len().min(MAX_PARTS) as u32);
        for parts in self.slots.iter().take(MAX_PARTS) {
            w.u32(parts.len().min(MAX_PARTS) as u32);
            for part in parts.iter().take(MAX_PARTS) {
                // 物品名不为空，空串表示缺这一件。
                w.bytes(part.as_deref().unwrap_or("").as_bytes());
            }
        }
    }

    pub(super) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let (units, order_slots, power) = (r.u32()?, r.u32()?, r.u32()?);
        let mut slots = Vec::new();
        for _ in 0..count(r, MAX_PARTS)? {
            let mut parts = Vec::new();
            for _ in 0..count(r, MAX_PARTS)? {
                parts.push(Some(text(r)?).filter(|n| !n.is_empty()));
            }
            slots.push(parts);
        }
        Ok(Self {
            slots,
            units,
            order_slots,
            power,
        })
    }
}
