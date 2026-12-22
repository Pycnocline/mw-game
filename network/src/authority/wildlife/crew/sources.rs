//! 搭建的料源：工程仓、它周围归下令者用的普通箱子，以及最近的一个在线库网终端。
//! 先用箱子里的，不够再从网络取。

use crate::authority::state::AuthorityState;
use mw_crew::DEPOT_REACH;
use mw_mod_containers::hopper::{port, Port};
use mw_mod_containers::{supply_stock, supply_take, ContainersStage};
use mw_session::PlayerId;
use mw_vault_host::VaultOp;
use std::collections::BTreeMap;

/// 物品键到件数。
pub(super) type Bill = BTreeMap<String, u32>;

/// 工程仓够得着的料源和里面的现货。
pub(super) struct Sources {
    /// 工程仓排第一。
    boxes: Vec<[i32; 3]>,
    boxed: Bill,
    /// 只用一个终端，免得同一张网算两遍。
    terminal: Option<[i32; 3]>,
    net: Bill,
}

/// 一批料要从哪里扣。
#[derive(Default)]
pub(super) struct Draw {
    pub(super) boxes: ContainersStage,
    pub(super) net: Option<([i32; 3], VaultOp)>,
}

impl Sources {
    pub(super) fn find(st: &mut AuthorityState, player: PlayerId, depot: [i32; 3]) -> Self {
        let mut boxes = vec![depot];
        let mut terminal = None;
        let span = -DEPOT_REACH..=DEPOT_REACH;
        for dx in span.clone() {
            for dy in span.clone() {
                for dz in span.clone() {
                    let at = [depot[0] + dx, depot[1] + dy, depot[2] + dz];
                    if at == depot {
                        continue;
                    }
                    if st.chests.containers.get(at).is_some() {
                        let block = st.block_at(at);
                        let name = block.and_then(|b| st.block_names.get(b.0 as usize));
                        let plain = name.is_some_and(|n| port(n) == Some(Port::Store));
                        if plain && st.may_use_depot(player, at) {
                            boxes.push(at);
                        }
                        continue;
                    }
                    let rank = (dx * dx + dy * dy + dz * dz, at);
                    let host = st.factory.as_mut();
                    if terminal.is_none_or(|best| rank < best)
                        && host.is_some_and(|f| f.vault_online(at))
                        && st.may_use_depot(player, at)
                    {
                        terminal = Some(rank);
                    }
                }
            }
        }
        let terminal = terminal.map(|(_, at)| at);
        let host = st.factory.as_mut();
        let net = terminal.and_then(|at| host?.vault_stock(at));
        Self {
            boxed: supply_stock(&st.chests.containers, &boxes),
            boxes,
            terminal,
            net: net.unwrap_or_default(),
        }
    }

    /// 全部现货合计。
    pub(super) fn stock(&self) -> Bill {
        let mut out = self.boxed.clone();
        for (item, n) in &self.net {
            let have = out.entry(item.clone()).or_insert(0);
            *have = have.saturating_add(*n);
        }
        out
    }

    /// 凑齐 `want`；合计不够时返回 `None`，不会只扣一部分。
    pub(super) fn draw(&self, st: &AuthorityState, want: &Bill) -> Option<Draw> {
        let mut near = Bill::new();
        let mut far = Vec::new();
        for (item, &n) in want {
            let own = self.boxed.get(item).map_or(0, |&have| have.min(n));
            near.insert(item.clone(), own);
            if own < n {
                let rest = n - own;
                if *self.net.get(item)? < rest {
                    return None;
                }
                far.push((item.clone(), rest));
            }
        }
        let net = (!far.is_empty()).then_some(VaultOp::Draw { items: far });
        Some(Draw {
            boxes: supply_take(&st.chests.containers, &self.boxes, &near)?,
            net: match net {
                Some(op) => Some((self.terminal?, op)),
                None => None,
            },
        })
    }
}
