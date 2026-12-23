//! 订单在单机里的入口：算计划、下单、看进度、撤单。规则在 `mw-vault-host`。

use crate::game::VoxelGame;
use crate::production::PlayState;
use mw_vault::Key;
pub use mw_vault_host::{OrderState, OrderView, PlanRow, PlanView};
use mw_world::BlockPos;

impl VoxelGame {
    fn orders<T>(&mut self, f: impl FnOnce(&mut PlayState) -> Option<T>) -> Option<T> {
        f(self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?)
    }

    /// 终端所在网络里有工艺卡能做出来的物品，按编号。
    pub fn order_craftables(&mut self, term: BlockPos) -> Vec<u32> {
        self.orders(|p| {
            let net = p.vault.as_ref()?;
            Some(net.craftables(term, &p.base.items, p.factory.as_ref()))
        })
        .unwrap_or_default()
    }

    /// 算一份计划，不扣料。终端不在线时为 `None`。
    pub fn order_plan(&mut self, term: BlockPos, item: Key, qty: u64) -> Option<PlanView> {
        self.orders(|p| {
            let net = p.vault.as_mut()?;
            net.plan_order(term, item, qty, &p.base.items, p.factory.as_ref())
        })
    }

    /// 确认下单：重新核对后扣料开工。缺料、订单太多或终端断网时返回 `false`。
    pub fn order_start(&mut self, term: BlockPos, item: Key, qty: u64) -> bool {
        self.orders(|p| {
            let net = p.vault.as_mut()?;
            Some(net.start_order(term, item, qty, &p.base.items, p.factory.as_ref()))
        })
        .unwrap_or(false)
    }

    /// 让终端所在网络里的 `item` 保持不少于 `target` 个，见 [`mw_vault_host`]。
    pub fn order_keep(&mut self, term: BlockPos, item: Key, target: u64) -> bool {
        self.orders(|p| Some(p.vault.as_mut()?.keep_stock(term, item, target)))
            .unwrap_or(false)
    }

    /// 全部订单，新的在前。断网的订单改走正在查看的终端 `term`。
    pub fn order_list(&mut self, term: BlockPos) -> Vec<OrderView> {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return Vec::new();
        };
        let Some(net) = p.vault.as_mut() else {
            return Vec::new();
        };
        let world = self.dim.streamer.world();
        net.orders_view(term, &p.base.items, world, p.factory.as_mut())
    }

    /// 撤单。进行中的订单停止开新批次；已经撤过的放弃等待机器里的料；结束的从列表里清掉。
    pub fn order_cancel(&mut self, term: BlockPos, id: u64) {
        if let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) {
            if let Some(net) = p.vault.as_mut() {
                net.cancel_order(term, id);
            }
        }
    }
}

/// 网页下单用的入口：与游戏内窗口同一份内容，写操作走服务端用的同一个 `apply_op`。
impl VoxelGame {
    /// 每个在线终端的可下单物品和订单。
    pub fn order_web_views(&mut self) -> Vec<mw_vault_host::WebTerminal> {
        let terms = self
            .orders(|p| Some(p.vault.as_ref()?.online_terminals()))
            .unwrap_or_default();
        terms
            .into_iter()
            .filter_map(|term| {
                let world = self.dim.streamer.world();
                let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
                let items = p.base.items.clone();
                let net = p.vault.as_mut()?;
                let view = net.terminal_view(
                    term,
                    &items,
                    world,
                    p.factory.as_mut(),
                    &Default::default(),
                )?;
                Some(view.web_json(term, &items))
            })
            .collect()
    }

    /// 执行一条下单、撤单或保持库存；终端不在线或库网不接受时返回 `false`。
    pub fn order_apply(&mut self, term: BlockPos, op: &mw_vault_host::VaultOp) -> bool {
        self.orders(|p| {
            let net = p.vault.as_mut()?;
            Some(net.apply_op(term, op, &p.base.items, p.factory.as_ref()))
        })
        .unwrap_or(false)
    }
}
