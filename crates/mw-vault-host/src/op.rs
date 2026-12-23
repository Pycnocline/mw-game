//! 联机玩家对库网的写操作及其字节格式。命令与崩溃重放的日志用同一份编码。
//!
//! 下单与撤单只动库网；存入与取出的背包一侧由调用方处理，这里只改库存，
//! 并且要么按给定数量整笔完成，要么什么都不改。

use crate::{GearOp, VaultNet};
use mw_factory_host::FactoryState;
use mw_items::ItemRegistry;
use mw_save::{Reader, Writer};
use mw_vault::media::Medium;
use mw_vault_site::Role;
use mw_world::{BlockPos, Face};

/// 一张订单最多做的数量。
pub const MAX_ORDER_QTY: u64 = 1_000_000;
/// 一次存取最多的件数。
pub const MAX_MOVE_QTY: u32 = 4096;
/// [`VaultOp::Put`] 的格号取这个值时，扣的是光标而不是背包格。
pub const VAULT_CURSOR: u16 = u16::MAX;
const MAX_NAME: usize = 64;
/// 一趟最多取的种类数。
const MAX_DRAW: u32 = 4096;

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
    /// 从网络取 `qty` 个 `item` 到背包。
    Take {
        /// 物品登记键。
        item: String,
        /// 件数，1 到 [`MAX_MOVE_QTY`]。
        qty: u32,
    },
    /// 把背包第 `slot` 格里的 `qty` 个 `item` 存进网络。
    Put {
        /// 主背包格序号；[`VAULT_CURSOR`] 表示从光标上拿着的那堆里存。
        slot: u16,
        /// 物品登记键，须与该格一致。
        item: String,
        /// 件数，1 到 [`MAX_MOVE_QTY`]。
        qty: u32,
    },
    /// 盘和工艺卡的操作。
    Gear(GearOp),
    /// 让 `item` 保持不少于 `target` 个；用撤单停掉。
    Keep {
        /// 物品登记键。
        item: String,
        /// 目标数量，1 到 [`MAX_ORDER_QTY`]。
        target: u64,
    },
    /// 工程单位一趟取走的各种料。只由服务端发起，玩家发来的一律拒绝。
    Draw {
        /// 物品登记键与件数，每种至多一行。
        items: Vec<(String, u32)>,
    },
    /// 扳手断开或接回线缆的一面；作用在线缆上而不是终端。
    CutFace {
        /// 面的序号，即 `mw_world::Face::ALL` 的下标。
        face: u8,
    },
}

fn read_name(r: &mut Reader<'_>) -> Result<String, String> {
    let name = r.bytes()?;
    if name.is_empty() || name.len() > MAX_NAME {
        return Err("物品名长度不对".into());
    }
    String::from_utf8(name.to_vec()).map_err(|e| e.to_string())
}

fn read_qty(r: &mut Reader<'_>) -> Result<u32, String> {
    match r.u32()? {
        n @ 1..=MAX_MOVE_QTY => Ok(n),
        _ => Err("存取数量超限".into()),
    }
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
            Self::Take { item, qty } => {
                w.u32(2).bytes(item.as_bytes()).u32(*qty);
            }
            Self::Put { slot, item, qty } => {
                w.u32(3)
                    .u32(u32::from(*slot))
                    .bytes(item.as_bytes())
                    .u32(*qty);
            }
            Self::Gear(gear) => {
                w.u32(4);
                gear.write(&mut w);
            }
            Self::Keep { item, target } => {
                w.u32(5).bytes(item.as_bytes()).u64(*target);
            }
            Self::Draw { items } => {
                w.u32(6).u32(items.len() as u32);
                for (item, qty) in items {
                    w.bytes(item.as_bytes()).u32(*qty);
                }
            }
            Self::CutFace { face } => {
                w.u32(7).u32(u32::from(*face));
            }
        }
        w.finish()
    }

    /// 解码，拒绝未知种类、越界取值与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let op = match r.u32()? {
            0 => {
                let item = read_name(&mut r)?;
                let qty = r.u64()?;
                if qty == 0 || qty > MAX_ORDER_QTY {
                    return Err("订单数量超限".into());
                }
                Self::OrderStart { item, qty }
            }
            1 => Self::OrderCancel { id: r.u64()? },
            2 => Self::Take {
                item: read_name(&mut r)?,
                qty: read_qty(&mut r)?,
            },
            3 => Self::Put {
                slot: u16::try_from(r.u32()?).map_err(|_| "背包格序号超限")?,
                item: read_name(&mut r)?,
                qty: read_qty(&mut r)?,
            },
            4 => Self::Gear(GearOp::read(&mut r)?),
            5 => {
                let item = read_name(&mut r)?;
                let target = r.u64()?;
                if target == 0 || target > MAX_ORDER_QTY {
                    return Err("常备数量超限".into());
                }
                Self::Keep { item, target }
            }
            6 => {
                let n = r.u32()?;
                if n == 0 || n > MAX_DRAW {
                    return Err("取料种类数超限".into());
                }
                let row = |r: &mut Reader<'_>| Ok((read_name(r)?, read_qty(r)?));
                let items: Result<_, String> = (0..n).map(|_| row(&mut r)).collect();
                Self::Draw { items: items? }
            }
            7 => match u8::try_from(r.u32()?) {
                Ok(face) if usize::from(face) < Face::ALL.len() => Self::CutFace { face },
                _ => return Err("断面的面序号超限".into()),
            },
            _ => return Err("未知库网操作".into()),
        };
        if !r.is_empty() {
            return Err("库网操作含多余数据".into());
        }
        Ok(op)
    }
}

impl VaultNet {
    /// `at` 处能不能做这个操作：盘和卡认各自的方块，断面认线缆，其余认在线的终端。
    pub fn op_target(&mut self, at: BlockPos, op: &VaultOp) -> bool {
        match op {
            VaultOp::Gear(gear) => self.gear_target(at, gear),
            VaultOp::CutFace { .. } => matches!(self.site().role_at(at), Some(Role::Line(..))),
            _ => self.is_terminal(at) && self.site().online(at),
        }
    }

    /// 在终端 `term` 上执行一个操作。返回 `false` 时状态没有变化。
    pub fn apply_op(
        &mut self,
        term: BlockPos,
        op: &VaultOp,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> bool {
        if let VaultOp::Gear(gear) = op {
            return self.gear_apply(term, gear, items);
        }
        if let VaultOp::CutFace { face } = op {
            let face = Face::ALL.get(usize::from(*face));
            return face.is_some_and(|&f| self.toggle_cut(term, f).is_some());
        }
        if !self.site().online(term) {
            return false;
        }
        match op {
            VaultOp::Gear(_) | VaultOp::CutFace { .. } => false,
            VaultOp::OrderStart { item, qty } => items
                .id(item)
                .is_some_and(|id| self.start_order(term, id.0, *qty, items, factory)),
            VaultOp::Keep { item, target } => items
                .id(item)
                .is_some_and(|id| self.keep_stock(term, id.0, *target)),
            VaultOp::OrderCancel { id } => {
                if self.stop_keep(*id) {
                    return true;
                }
                let found = self.orders.list.iter().any(|o| o.id == *id);
                if found {
                    self.cancel_order(term, *id);
                }
                found
            }
            VaultOp::Take { item, qty } => self.take_exact(term, item, *qty, items),
            VaultOp::Draw { items: rows } => {
                for (i, (item, qty)) in rows.iter().enumerate() {
                    if self.take_exact(term, item, *qty, items) {
                        continue;
                    }
                    // 刚取出的放回原处。
                    for (item, qty) in &rows[..i] {
                        if let Some(id) = items.id(item) {
                            self.put(term, Medium::Item, id.0, u64::from(*qty));
                        }
                    }
                    return false;
                }
                true
            }
            VaultOp::Put { item, qty, .. } => {
                let Some(key) = items.id(item).map(|i| i.0) else {
                    return false;
                };
                let n = u64::from(*qty);
                match self.put(term, Medium::Item, key, n) {
                    Some(Ok(put)) if put == n => true,
                    Some(Ok(put)) => {
                        self.take(term, Medium::Item, key, put, put);
                        false
                    }
                    _ => false,
                }
            }
        }
    }

    /// 正好取出 `qty` 件；取不够就放回，返回 `false`。
    fn take_exact(&mut self, term: BlockPos, item: &str, qty: u32, items: &ItemRegistry) -> bool {
        let Some(key) = items.id(item).map(|i| i.0) else {
            return false;
        };
        let n = u64::from(qty);
        match self.take(term, Medium::Item, key, n, n) {
            Some(Ok(got)) if got == n => true,
            Some(Ok(got)) => {
                self.put(term, Medium::Item, key, got);
                false
            }
            _ => false,
        }
    }
}
