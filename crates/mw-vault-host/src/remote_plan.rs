//! 联机下单前的计划：客户端随终端查询带上要算的东西，服务端把计划随内容一起回。

use crate::{VaultNet, MAX_ORDER_QTY};
use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{Reader, Writer};
use mw_world::BlockPos;

/// 名字长度上限，与写命令一致。
const MAX_NAME: usize = 64;
/// 一份计划最多带的行数。
const MAX_ROWS: usize = 256;

/// 要算哪份计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanAsk {
    /// 产物登记键。
    pub item: String,
    /// 数量，1 到 [`MAX_ORDER_QTY`]。
    pub qty: u64,
}

/// 计划里一种物品的账，含义同 [`crate::PlanRow`]。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemotePlanRow {
    /// 物品登记键。
    pub item: String,
    /// 直接用库存的数量。
    pub used: u64,
    /// 缺的数量。
    pub missing: u64,
    /// 要现做的数量。
    pub made: u64,
}

/// 一份计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemotePlan {
    /// 这份计划回的是哪次请求。
    pub ask: PlanAsk,
    /// 缺料的排在前面。
    pub rows: Vec<RemotePlanRow>,
    /// 能否开工。
    pub ready: bool,
}

fn text(r: &mut Reader<'_>) -> Result<String, String> {
    let b = r.bytes()?;
    if b.len() > MAX_NAME {
        return Err("物品名过长".into());
    }
    String::from_utf8(b.to_vec()).map_err(|e| e.to_string())
}

impl PlanAsk {
    /// 请求编码后的长度上限。
    pub const MAX_BYTES: usize = MAX_NAME + 16;

    fn write(&self, w: &mut Writer) {
        w.bytes(self.item.as_bytes()).u64(self.qty);
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let item = text(r)?;
        let qty = r.u64()?;
        if item.is_empty() || !(1..=MAX_ORDER_QTY).contains(&qty) {
            return Err("计划请求超限".into());
        }
        Ok(Self { item, qty })
    }

    /// 编码为字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.write(&mut w);
        w.finish()
    }

    /// 解码，拒绝超限与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let ask = Self::read(&mut r)?;
        if !r.is_empty() {
            return Err("计划请求含多余数据".into());
        }
        Ok(ask)
    }
}

impl RemotePlan {
    pub(crate) fn write(&self, w: &mut Writer) {
        self.ask.write(w);
        w.u32(u32::from(self.ready)).u32(self.rows.len() as u32);
        for row in &self.rows {
            w.bytes(row.item.as_bytes())
                .u64(row.used)
                .u64(row.missing)
                .u64(row.made);
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let ask = PlanAsk::read(r)?;
        let ready = r.u32()? != 0;
        let n = r.u32()? as usize;
        if n > MAX_ROWS {
            return Err("计划行数超限".into());
        }
        let mut rows = Vec::new();
        for _ in 0..n {
            rows.push(RemotePlanRow {
                item: text(r)?,
                used: r.u64()?,
                missing: r.u64()?,
                made: r.u64()?,
            });
        }
        Ok(Self { ask, rows, ready })
    }
}

impl VaultNet {
    /// 给联机终端算一份计划，不扣料。终端不在线、物品不认识或数量超限时为 `None`。
    pub fn remote_plan(
        &mut self,
        term: BlockPos,
        ask: PlanAsk,
        items: &ItemRegistry,
        factory: Option<&FactoryState>,
    ) -> Option<RemotePlan> {
        if !(1..=MAX_ORDER_QTY).contains(&ask.qty) {
            return None;
        }
        let key = items.id(&ask.item)?.0;
        let plan = self.plan_order(term, key, ask.qty, items, factory)?;
        let rows = plan
            .rows
            .into_iter()
            .filter(|r| (r.item as usize) < items.len())
            .take(MAX_ROWS)
            .map(|r| RemotePlanRow {
                item: items.get(ItemId(r.item)).key.clone(),
                used: r.used,
                missing: r.missing,
                made: r.made,
            })
            .collect();
        Some(RemotePlan {
            ask,
            rows,
            ready: plan.ready,
        })
    }
}
