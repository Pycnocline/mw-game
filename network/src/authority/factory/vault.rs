//! 库网在服务端的运行：跟着工厂镜像记摆放、按游戏时间推进订单、随存档域读写。
//!
//! 状态与规则在 `mw-vault-host`，与单机同一份。玩家对库网的命令和查询还没有接入。

mod external;
mod ports;
mod probe;
use super::FactoryHost;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, split_qualified, AuthorityState};
use anyhow::{anyhow, Result};
use mw_items::ItemRegistry;
use mw_items::RecipeRegistry;
use mw_runtime::PackPlan;
use mw_save::{DirStore, StateStore};
use mw_vault_host::{BagMove, GearEnv, GearOp, PlanAsk, RemotePage, TerminalView};
use mw_vault_host::{VaultNet, VaultOp};
use mw_world::{BlockId, BlockRegistry};
use mw_world::{BlockPos, ChunkPos, Registry, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

mod blocks;
mod web;

pub(super) struct ServerVault {
    net: VaultNet,
    items: ItemRegistry,
    recipes: RecipeRegistry,
    /// 装配台与供料口的方块编号。
    providers: [Option<BlockId>; 2],
    /// 查询供料终端时认方块名用。
    blocks: blocks::Defs,
    /// 写操作计数，随存档写出；崩溃重放按它判断日志记录是否已含。
    rev: u64,
}

/// 库网写操作在交接日志里的域名。
pub(in crate::authority) const VAULT_JOURNAL: &str = "base:authority-vault";
const REV_STATE: &str = "authority-vault-rev";

impl FactoryHost {
    /// 装配计划带库网包时建库网。存档域读不出就不装配，免得下次存档把原数据写成空的。
    pub(super) fn open_vault(
        &mut self,
        plan: &PackPlan,
        registry: &Registry,
        order: &[String],
        store: &mut DirStore,
    ) {
        if !plan.contains("vault") {
            return;
        }
        // 与工厂同一张装配表另建一份，编号一致。
        let (items, recipes) = match crate::authority::pack_wire::build_ordered(plan, order) {
            Ok(built) => built,
            Err(e) => {
                eprintln!("mw-network: 库网未装配：{e}");
                return;
            }
        };
        let mut net = VaultNet::new(registry);
        let mut failed = net.load_state(store, &items);
        let rev = match store.read_state(REV_STATE) {
            Ok(None) => 0,
            Ok(Some(b)) => match b.as_slice().try_into() {
                Ok(b) => u64::from_le_bytes(b),
                Err(_) => {
                    failed.push(format!("{REV_STATE}：长度不对"));
                    0
                }
            },
            Err(e) => {
                failed.push(format!("{REV_STATE}：{e}"));
                0
            }
        };
        if failed.is_empty() {
            let providers =
                ["base:vault_assembler", "base:vault_port_feed"].map(|n| registry.lookup(n));
            self.vault = Some(ServerVault {
                net,
                items,
                recipes,
                providers,
                blocks: blocks::Defs::copy(registry),
                rev,
            });
        } else {
            eprintln!(
                "mw-network: 库网未装配，存档域读不出：{}",
                failed.join("、")
            );
        }
    }

    /// `pos` 处是在线的库网终端时，给出终端内容。
    pub(in crate::authority) fn vault_view_with(
        &mut self,
        pos: [i32; 3],
        plan: Option<PlanAsk>,
        external: &BTreeMap<u32, u64>,
    ) -> Option<TerminalView> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_mut()?;
        let mut page = v.net.remote_page(at, &v.items, &self.mirror, &v.blocks);
        if let Some(RemotePage::Port { fluid, item }) = page.as_mut() {
            if let Some(id) = v.net.port_item(at) {
                *item = v.items.get(id).key.clone();
            }
            let key = v.net.port_fluid(at);
            let key = key.and_then(|k| self.state.industry.fluid_key(k));
            *fluid = key.unwrap_or_default().to_owned();
        }
        if page.as_ref().is_some_and(RemotePage::stands_alone) {
            return Some(TerminalView {
                page,
                disks: v.net.disk_use(at),
                ..TerminalView::default()
            });
        }
        if !v.net.is_terminal(at) {
            return None;
        }
        let mut view =
            v.net
                .terminal_view(at, &v.items, &self.mirror, Some(&mut self.state), external)?;
        view.plan = plan.and_then(|ask| v.net.remote_plan(at, ask, &v.items, Some(&self.state)));
        view.page = page;
        Some(view)
    }

    #[cfg(test)]
    pub(in crate::authority) fn vault_view(
        &mut self,
        pos: [i32; 3],
        plan: Option<PlanAsk>,
    ) -> Option<TerminalView> {
        self.vault_view_with(pos, plan, &BTreeMap::new())
    }

    /// `pos` 处方块里还存着盘、卡或部件。
    pub(in crate::authority) fn vault_holds(&mut self, pos: [i32; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_mut().is_some_and(|v| v.net.holds_items(at))
    }

    /// `pos` 处是在线的库网终端。
    pub(in crate::authority) fn vault_online(&mut self, pos: [i32; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let v = self.vault.as_mut();
        v.is_some_and(|v| v.net.is_terminal(at) && v.net.site().online(at))
    }

    /// 终端 `pos` 所在网络里各物品的现货，按物品键。
    pub(in crate::authority) fn vault_stock(
        &mut self,
        pos: [i32; 3],
    ) -> Option<BTreeMap<String, u32>> {
        let v = self.vault.as_mut()?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        v.net.item_stock(at, &v.items)
    }

    /// 库网方块所在的区块。
    pub(super) fn vault_chunks(&self) -> Option<BTreeSet<ChunkPos>> {
        self.vault.as_ref().map(|v| v.net.chunks())
    }

    /// 库网写操作计数；没有库网为 0。
    pub(in crate::authority) fn vault_rev(&self) -> u64 {
        self.vault.as_ref().map_or(0, |v| v.rev)
    }

    /// `pos` 能接这个写操作：盘架操作要是盘架，其余要是在线终端。
    pub(in crate::authority) fn vault_ready(&mut self, pos: [i32; 3], op: &VaultOp) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_mut().is_some_and(|v| match op {
            VaultOp::Gear(gear) => v.net.gear_target(at, gear),
            _ => v.net.is_terminal(at) && v.net.site().online(at),
        })
    }

    /// 盘和卡操作里背包的变化；做不成时为 `None`。
    pub(in crate::authority) fn vault_gear_bag(
        &mut self,
        pos: [i32; 3],
        op: &GearOp,
    ) -> Option<BagMove> {
        let v = self.vault.as_mut()?;
        let env = GearEnv {
            items: &v.items,
            recipes: &v.recipes,
            world: &self.mirror,
            assembler: v.providers[0],
            feed_port: v.providers[1],
        };
        v.net
            .gear_bag(BlockPos::new(pos[0], pos[1], pos[2]), op, &env)
    }

    /// 执行一个写操作。成功时修订加一，失败时状态不变。
    pub(in crate::authority) fn vault_apply(&mut self, pos: [i32; 3], op: &VaultOp) -> bool {
        if !self.vault_ready(pos, op) {
            return false;
        }
        let Some(v) = self.vault.as_mut() else {
            return false;
        };
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let done = v.net.apply_op(at, op, &v.items, Some(&self.state));
        v.rev += u64::from(done);
        done
    }

    pub(super) fn vault_events(&mut self, events: &[WorldEvent]) {
        if let Some(v) = self.vault.as_mut() {
            v.net.apply(&self.mirror, events, events);
        }
    }

    /// 订单按游戏时间走。
    pub(super) fn tick_vault(&mut self, dt_ms: u64) {
        if let Some(v) = self.vault.as_mut() {
            v.net
                .tick_orders(Some(&mut self.state), &self.mirror, &v.items, dt_ms);
        }
    }

    pub(super) fn save_vault(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match self.vault.as_mut() {
            Some(v) => {
                let mut failed = v.net.save_state(store, &v.items);
                if let Err(e) = store.write_state(REV_STATE, &v.rev.to_le_bytes()) {
                    failed.push(format!("{REV_STATE}：{e}"));
                }
                failed
            }
            None => Vec::new(),
        }
    }
}

impl AuthorityState {
    /// 写操作对应的日志部分：终端坐标后接操作编码。
    pub(in crate::authority) fn vault_part(&self, pos: [i32; 3], op: &VaultOp) -> Option<Part> {
        let pre = self.factory.as_ref()?.vault_rev();
        let mut stage: Vec<u8> = pos.iter().flat_map(|c| c.to_le_bytes()).collect();
        stage.extend(op.encode());
        Some(Part {
            name: qualify(VAULT_JOURNAL, &self.cur_dim),
            pre,
            post: pre + 1,
            stage,
        })
    }
}

/// 重放用：某条记录所在维度的库网修订。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| {
        st.factory.as_ref().map_or(0, FactoryHost::vault_rev)
    })
}

/// 重放用：按记录重新执行一次写操作。
///
/// 这里只动库网（背包一侧由玩家域自己重放）。做不成时库网没动，记一行并把修订对齐，不拒绝开服。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let (head, body) = stage
        .split_at_checked(12)
        .ok_or_else(|| anyhow!("vault stage too short"))?;
    let pos = std::array::from_fn(|i| {
        i32::from_le_bytes(head[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]))
    });
    let op = VaultOp::decode(body).map_err(anyhow::Error::msg)?;
    st.in_dim(&dim, |st| {
        st.sync_factory()?;
        let host = st
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("no factory line"))?;
        if !host.vault_apply(pos, &op) {
            eprintln!("mw-network: 重放库网操作没有成功，已略过：{op:?}");
        }
        if let Some(v) = host.vault.as_mut() {
            v.rev = post_rev;
        }
        Ok(())
    })?
}

#[cfg(test)]
mod tests;
