//! 联机终端看到的内容及其字节格式：库存与订单。物品一律按登记键传，两端编号不必一致。

use crate::DiskUse;
use crate::{OrderState, RemotePage, RemotePlan, VaultNet};
use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry};
use mw_save::{Reader, Writer};
use mw_vault::media::Medium;
use mw_vault::terminal::Terminal;
use mw_world::{BlockAccess, BlockPos};
use std::collections::BTreeMap;

const VERSION: u32 = 4;
/// 一次回复最多带的库存行数，超出时置 [`TerminalView::truncated`]。
pub const MAX_LINES: usize = 2000;

/// 一行库存。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteLine {
    /// 物品登记键；流体是流体编号的十进制。
    pub key: String,
    /// 是否流体。
    pub fluid: bool,
    /// 数量，流体按毫升。
    pub count: u64,
    /// 有工艺卡能做。
    pub craftable: bool,
}

/// 一张订单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteOrder {
    /// 订单号。
    pub id: u64,
    /// 产物登记键。
    pub item: String,
    /// 下单数量。
    pub qty: u64,
    /// 已完成批数。
    pub done: u64,
    /// 总批数。
    pub total: u64,
    /// 当前状态。
    pub state: OrderState,
}

/// 一个在线终端的内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalView {
    /// 库存行；能做但没有库存的物品数量记 0。
    pub lines: Vec<RemoteLine>,
    /// 订单，新的在前。
    pub orders: Vec<RemoteOrder>,
    /// 库存行超过上限被截掉了一部分。
    pub truncated: bool,
    /// 这次查询要的计划。
    pub plan: Option<RemotePlan>,
    /// 打开的不是库存页时的窗口内容。
    pub page: Option<RemotePage>,
    /// 网络里物品盘的占用。
    pub disks: DiskUse,
}

const STATES: [OrderState; 14] = [
    OrderState::Running,
    OrderState::Queued,
    OrderState::NoPower,
    OrderState::OutputFull,
    OrderState::NoMachine,
    OrderState::MachineBusy,
    OrderState::Overdue,
    OrderState::Offline,
    OrderState::StorageFull,
    OrderState::Cancelling,
    OrderState::Cancelled,
    OrderState::Done,
    OrderState::Keeping,
    OrderState::KeepShort,
];

impl TerminalView {
    /// 编码为字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(VERSION).u32(u32::from(self.truncated));
        w.u32(self.lines.len() as u32);
        for l in &self.lines {
            w.bytes(l.key.as_bytes())
                .u32(u32::from(l.fluid) | (u32::from(l.craftable) << 1))
                .u64(l.count);
        }
        w.u32(self.orders.len() as u32);
        for o in &self.orders {
            let state = STATES.iter().position(|&s| s == o.state).unwrap_or(0);
            w.u64(o.id)
                .bytes(o.item.as_bytes())
                .u64(o.qty)
                .u64(o.done)
                .u64(o.total)
                .u32(state as u32);
        }
        w.u32(u32::from(self.plan.is_some()));
        if let Some(plan) = &self.plan {
            plan.write(&mut w);
        }
        w.u32(u32::from(self.page.is_some()));
        if let Some(page) = &self.page {
            page.write(&mut w);
        }
        let d = &self.disks;
        w.u32(d.disks).u64(d.used).u64(d.cap);
        w.u32(d.kinds).u32(d.kinds_cap);
        w.finish()
    }

    /// 解码，拒绝未知版本、超限与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).map_err(|e| e.to_string());
        let mut r = Reader::new(bytes);
        if r.u32()? != VERSION {
            return Err("库网内容版本不认识".into());
        }
        let truncated = r.u32()? != 0;
        let n = r.u32()? as usize;
        if n > MAX_LINES {
            return Err("库网内容行数超限".into());
        }
        let mut lines = Vec::new();
        for _ in 0..n {
            let key = text(r.bytes()?)?;
            let flags = r.u32()?;
            lines.push(RemoteLine {
                key,
                fluid: flags & 1 != 0,
                craftable: flags & 2 != 0,
                count: r.u64()?,
            });
        }
        let mut orders = Vec::new();
        for _ in 0..r.u32()? {
            let id = r.u64()?;
            let item = text(r.bytes()?)?;
            let (qty, done, total) = (r.u64()?, r.u64()?, r.u64()?);
            let state = *STATES.get(r.u32()? as usize).ok_or("未知订单状态")?;
            orders.push(RemoteOrder {
                id,
                item,
                qty,
                done,
                total,
                state,
            });
        }
        let plan = match r.u32()? {
            0 => None,
            _ => Some(RemotePlan::read(&mut r)?),
        };
        let page = match r.u32()? {
            0 => None,
            _ => Some(RemotePage::read(&mut r)?),
        };
        let disks = DiskUse {
            disks: r.u32()?,
            used: r.u64()?,
            cap: r.u64()?,
            kinds: r.u32()?,
            kinds_cap: r.u32()?,
        };
        if !r.is_empty() {
            return Err("库网内容含多余数据".into());
        }
        Ok(Self {
            lines,
            orders,
            truncated,
            plan,
            page,
            disks,
        })
    }
}

impl VaultNet {
    /// `term` 处终端的内容；终端不在线时为 `None`。
    pub fn terminal_view(
        &mut self,
        term: BlockPos,
        items: &ItemRegistry,
        world: &dyn BlockAccess,
        factory: Option<&mut FactoryState>,
        external: &BTreeMap<u32, u64>,
    ) -> Option<TerminalView> {
        if !self.site().online(term) {
            return None;
        }
        let key_of =
            |k: u32| ((k as usize) < items.len()).then(|| items.get(ItemId(k)).key.clone());
        let name = |m: Medium, k: u32| match m {
            Medium::Item => key_of(k).unwrap_or_default(),
            Medium::Fluid => factory
                .as_deref()
                .and_then(|f| f.industry.fluid_key(k))
                // 编号在前，登记名在后，客户端没有工厂的液体表也能显示名字。
                .map_or_else(|| k.to_string(), |key| format!("{k}:{key}")),
        };
        let entries = self.entries_with(term, &Terminal::default(), &name, external)?;
        let mut lines: Vec<RemoteLine> = entries
            .into_iter()
            .map(|e| RemoteLine {
                key: e.name,
                fluid: e.medium == Medium::Fluid,
                count: e.count,
                craftable: e.craftable,
            })
            .collect();
        for k in self.craftables(term, items, factory.as_deref()) {
            let Some(key) = key_of(k) else { continue };
            match lines.iter_mut().find(|l| !l.fluid && l.key == key) {
                Some(l) => l.craftable = true,
                None => lines.push(RemoteLine {
                    key,
                    fluid: false,
                    count: 0,
                    craftable: true,
                }),
            }
        }
        let truncated = lines.len() > MAX_LINES;
        lines.truncate(MAX_LINES);
        let orders = self
            .orders_view(term, items, world, factory)
            .into_iter()
            .filter_map(|o| {
                Some(RemoteOrder {
                    id: o.id,
                    item: key_of(o.item)?,
                    qty: o.qty,
                    done: o.done,
                    total: o.total,
                    state: o.state,
                })
            })
            .collect();
        Some(TerminalView {
            lines,
            orders,
            truncated,
            plan: None,
            page: None,
            disks: self.disk_use(term),
        })
    }
}
