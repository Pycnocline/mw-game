//! 联机玩家对库网的写操作及其字节格式。命令与崩溃重放的日志用同一份编码。
//!
//! 目前只有不经过玩家背包的下单与撤单。

use crate::VaultNet;
use mw_factory_host::FactoryState;
use mw_items::ItemRegistry;
use mw_save::{Reader, Writer};
use mw_world::BlockPos;

/// 一张订单最多做的数量。
pub const MAX_ORDER_QTY: u64 = 1_000_000;
const MAX_NAME: usize = 64;

/// 一个写操作，作用在某个终端上。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultOp {
    /// 下单做 `qty` 个 `item`。
    OrderStart {
        /// 物品登记键。
        item: String,
        /// 数量，1 到 [`MAX_ORDER_QTY`]。
        qty: u64,
    },
    /// 撤单或清掉已结束的订单。
    OrderCancel {
        /// 订单号。
        id: u64,
    },
}

impl VaultOp {
    /// 编码为字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match self {
            Self::OrderStart { item, qty } => {
                w.u32(0).bytes(item.as_bytes()).u64(*qty);
            }
            Self::OrderCancel { id } => {
                w.u32(1).u64(*id);
            }
        }
        w.finish()
    }

    /// 解码，拒绝未知种类、越界取值与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let op = match r.u32()? {
            0 => {
                let name = r.bytes()?;
                if name.is_empty() || name.len() > MAX_NAME {
                    return Err("订单物品名长度不对".into());
                }
                let item = String::from_utf8(name.to_vec()).map_err(|e| e.to_string())?;
                let qty = r.u64()?;
                if qty == 0 || qty > MAX_ORDER_QTY {
                    return Err("订单数量超限".into());
                }
                Self::OrderStart { item, qty }
            }
            1 => Self::OrderCancel { id: r.u64()? },
            _ => return Err("未知库网操作".into()),
        };
        if !r.is_empty() {
            return Err("库网操作含多余数据".into());
        }
        Ok(op)
    }
}

impl VaultNet {
    /// 在终端 `term` 上执行一个操作。返回 `false` 时状态没有变化。
    pub fn apply_op(
        &mut self,
        term: BlockPos,
        op: &VaultOp,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> bool {
        if !self.site().online(term) {
            return false;
        }
        match op {
            VaultOp::OrderStart { item, qty } => items
                .id(item)
                .is_some_and(|id| self.start_order(term, id.0, *qty, items, factory)),
            VaultOp::OrderCancel { id } => {
                let found = self.orders.list.iter().any(|o| o.id == *id);
                if found {
                    self.cancel_order(term, *id);
                }
                found
            }
        }
    }
}
