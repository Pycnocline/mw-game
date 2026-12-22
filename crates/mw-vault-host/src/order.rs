//! 订单：按网络里摆着的工艺卡算计划，确认后扣料开工，进度随档保存。
//!
//! 每张订单带自己的 [`Engine`] 和 [`Dispatch`]，从下单的终端所在网络取料、回料。
//! 送料收料见 `machines.rs`，对外接口见 `api.rs`。

mod api;
mod fresh;
mod machines;
mod save;
mod view;
pub use api::{OrderState, OrderView, PlanRow, PlanView};

use crate::{ItemNames, VaultNet};
use mw_items::ItemRegistry;
use mw_vault::card::{CardBook, CardId, CardKind};
use mw_vault::codec::decode_card;
use mw_vault::dispatch::Dispatch;
use mw_vault::engine::Engine;
use mw_vault::processor::Processor;
use mw_vault::Key;
use mw_world::BlockPos;

/// 一张订单同时在做的批数。能同时做几张订单由网络的算力决定，见 `mw_mod_vault::Compute`。
const PARALLEL: u32 = 4;
/// 最多保留的订单数，含已结束还没清掉的。
pub(crate) const MAX_ORDERS: usize = 16;
/// 每张订单里唯一那个任务的编号。
pub(crate) const JOB: u64 = 0;

pub(crate) fn processor() -> Processor {
    Processor {
        parallel: PARALLEL,
        item_buffer: u64::MAX,
        fluid_buffer: u64::MAX,
    }
}

pub(crate) struct Order {
    pub id: u64,
    /// 取料、回料走这个终端所在的网络。
    pub term: BlockPos,
    pub key: Key,
    pub qty: u64,
    /// 下单时一共要做的批数。
    pub total: u64,
    /// 撤单时丢掉、没做完的批数。
    pub dropped: u64,
    pub engine: Engine,
    pub dispatch: Dispatch,
}

impl Order {
    /// 还要继续做，或机器里还有料没收回。
    pub(crate) fn live(&self) -> bool {
        self.engine
            .job(JOB)
            .is_some_and(|j| j.state == mw_vault::job::State::Running || !j.flights.is_empty())
    }
}

#[derive(Default)]
pub(crate) struct Orders {
    pub list: Vec<Order>,
    pub next_id: u64,
}

/// 终端所在网络里全部能用的卡。`has_machine` 回答供料口旁边有没有能送料的机器。
pub(crate) fn book(
    net: &VaultNet,
    items: &ItemRegistry,
    term: BlockPos,
    has_machine: &dyn Fn(BlockPos) -> bool,
) -> CardBook {
    let mut book = CardBook::new();
    let mut next: CardId = 0;
    for pos in net.site().peers_of(term) {
        let Some(provider) = net.providers.get(pos) else {
            continue;
        };
        for bytes in provider.cards.iter().flatten() {
            let Ok(mut card) = decode_card(bytes, &ItemNames(items)) else {
                continue;
            };
            card.id = next;
            next += 1;
            let process = card.kind == CardKind::Process;
            card.machine = (process && has_machine(pos)).then_some(provider.id);
            book.add(card);
        }
    }
    book
}
