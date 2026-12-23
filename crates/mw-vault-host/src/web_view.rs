//! 网页下单页要的内容：有哪些在线终端，每个终端能做什么、有多少、订单进度如何。

use crate::{OrderState, TerminalView, VaultNet};
use mw_items::ItemRegistry;
use mw_world::BlockPos;
use serde_json::{json, Value};

/// 下单页里一个终端的内容；宿主只转交，不解读。
pub type WebTerminal = Value;

impl VaultNet {
    /// 在线的库网终端坐标，按坐标序。
    pub fn online_terminals(&self) -> Vec<BlockPos> {
        let site = self.site();
        site.placed()
            .map(|(pos, _)| pos)
            .filter(|&pos| self.is_terminal(pos) && site.online(pos))
            .collect()
    }
}

fn state_key(state: OrderState) -> &'static str {
    match state {
        OrderState::Running => "running",
        OrderState::Queued => "queued",
        OrderState::NoPower => "no_power",
        OrderState::OutputFull => "output_full",
        OrderState::NoMachine => "no_machine",
        OrderState::MachineBusy => "machine_busy",
        OrderState::Overdue => "overdue",
        OrderState::Offline => "offline",
        OrderState::StorageFull => "storage_full",
        OrderState::Cancelling => "cancelling",
        OrderState::Cancelled => "cancelled",
        OrderState::Done => "done",
        OrderState::Keeping => "keeping",
        OrderState::KeepShort => "keep_short",
    }
}

impl TerminalView {
    /// 一个终端的 JSON：可下单的物品（带现货）和订单。与游戏内终端看的是同一份内容。
    pub fn web_json(&self, at: BlockPos, items: &ItemRegistry) -> Value {
        let name = |key: &str| {
            items
                .id(key)
                .map_or_else(|| key.to_owned(), |id| items.get(id).name.clone())
        };
        let craftable: Vec<Value> = self
            .lines
            .iter()
            .filter(|l| l.craftable && !l.fluid)
            .map(|l| json!({"key": l.key, "name": name(&l.key), "stock": l.count}))
            .collect();
        let orders: Vec<Value> = self
            .orders
            .iter()
            .map(|o| {
                json!({"id": o.id, "name": name(&o.item), "qty": o.qty, "done": o.done,
                       "total": o.total, "state": state_key(o.state)})
            })
            .collect();
        json!({"at": [at.x, at.y, at.z], "items": craftable, "orders": orders})
    }
}
