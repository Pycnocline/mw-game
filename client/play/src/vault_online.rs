//! 联机终端页：把服务端发来的内容按本机的名称、查询条件排成行。

use crate::game::VoxelGame;
use crate::{VaultFilter, VaultLine};
use mw_world::{BlockAccess, BlockRegistry};

/// 服务端发来的一行库存：登记键、是否流体、数量、能否下单做。
pub type OnlineLine<'a> = (&'a str, bool, u64, bool);

impl VoxelGame {
    /// 把服务端的库存行按 `f` 过滤排序。本机物品表里没有的物品略过。
    pub fn online_vault_lines<'a>(
        &self,
        lines: impl IntoIterator<Item = OnlineLine<'a>>,
        f: &VaultFilter,
    ) -> Vec<VaultLine> {
        let needle = f.search.to_lowercase();
        let items = self.items();
        let mut out: Vec<VaultLine> = lines
            .into_iter()
            .filter(|&(_, fluid, ..)| if fluid { f.fluids } else { f.items })
            .filter_map(|(key, fluid, count, craftable)| {
                let (id, name) = if fluid {
                    let (id, fluid_key) = key.split_once(':').unwrap_or((key, ""));
                    let id: u32 = id.parse().ok()?;
                    let name = match fluid_key {
                        "" => format!("#{id}"),
                        k => crate::look_factory::fluid_name(k).unwrap_or_else(|| k.to_owned()),
                    };
                    (id, name)
                } else {
                    let id = items.id(key)?;
                    (id.0, crate::i18n::item_def_name(items.get(id)))
                };
                (name.to_lowercase().contains(&needle) || key.contains(&needle)).then_some(
                    VaultLine {
                        key: id,
                        fluid,
                        name,
                        count,
                        craftable,
                    },
                )
            })
            .collect();
        out.sort_by(|a, b| match f.by_count {
            true => a.count.cmp(&b.count).then(a.key.cmp(&b.key)),
            false => a.name.cmp(&b.name).then(a.key.cmp(&b.key)),
        });
        if f.descending {
            out.reverse();
        }
        out
    }

    /// 这个方块在联机局里右键是否向服务端要库网窗口（终端、盘架、机柜）。
    pub(crate) fn online_terminal_at(&self, id: mw_world::BlockId) -> bool {
        // 机柜按朝向有几个方块状态，认第一个。
        let id = self.registry().state(id).map_or(id, |s| s.first);
        [
            "base:rack_cabinet",
            "base:vault_term",
            "base:vault_wireless_point",
            "base:vault_term_craft",
            "base:vault_term_card",
            "base:vault_term_feed",
            "base:vault_rack",
            "base:vault_bulk_core",
            "base:vault_port_out",
            "base:vault_port_signal",
        ]
        .iter()
        .any(|name| self.registry().lookup(name) == Some(id))
    }

    /// 右键的是不是库存信号口。
    pub fn online_signal_port(&self, pos: mw_world::BlockPos) -> bool {
        let port = self.registry().lookup("base:vault_port_signal");
        port.is_some() && self.dim.streamer.world().block(pos) == port
    }

    /// 库存信号口现状的提示，`item` 是登记键，空串是没指定。
    pub fn signal_port_notice(&self, item: &str, target: u32, level: u32) -> String {
        let named = self.items().id(item);
        let named = named.map(|id| crate::i18n::item_def_name(self.items().get(id)));
        crate::vault_disks::signal_notice(named, target, level as u8)
    }

    /// 右键的是不是流体导出口（空手时换液体）。
    pub fn online_export_port(&self, pos: mw_world::BlockPos) -> bool {
        let port = self.registry().lookup("base:vault_port_out");
        port.is_some() && self.dim.streamer.world().block(pos) == port
    }

    /// 拿着的东西能指定给导出口时，返回它的登记键。
    pub fn online_port_item(&self, held: Option<mw_items::ItemStack>) -> Option<String> {
        held.map(|stack| self.items().get(stack.item).key.clone())
    }

    /// 导出口现在送什么，给玩家的提示。`asked` 是刚才是否拿着东西点的。
    pub fn port_notice(
        &self,
        pos: mw_world::BlockPos,
        fluid: &str,
        item: &str,
        asked: bool,
    ) -> String {
        let named = self.items().id(item);
        let named = named.map(|id| crate::i18n::item_def_name(self.items().get(id)));
        let say = |key: &str, name: &str| crate::i18n::tr_args(key, &[("item", name)]);
        match (asked, named) {
            (true, Some(name)) => say("play.vault.port_set", &name),
            (true, None) => crate::i18n::tr("play.vault.port_cleared"),
            _ if !fluid.is_empty() => {
                let name =
                    crate::look_factory::fluid_name(fluid).unwrap_or_else(|| fluid.to_owned());
                crate::i18n::tr_args("play.vault.port_fluid_set", &[("fluid", &name)])
            }
            (false, Some(name)) => say("play.vault.port_shows", &name),
            (false, None) if self.beside_tank(pos) => crate::i18n::tr("play.vault.port_fluid_off"),
            (false, None) => crate::i18n::tr("play.vault.port_empty"),
        }
    }

    fn beside_tank(&self, pos: mw_world::BlockPos) -> bool {
        let tank = self.registry().lookup("base:tank");
        let world = self.dim.streamer.world();
        [-1, 1].into_iter().any(|d| {
            [[d, 0, 0], [0, d, 0], [0, 0, d]]
                .into_iter()
                .any(|step| tank.is_some() && world.block(pos.offset(step)) == tank)
        })
    }

    /// 右键单品巨库控制器是为了看现状或开关超量销毁时给出开关与否：
    /// 空手只看，拿扳手切换；拿着别的东西是指定物品，返回 `None`。
    pub fn online_bulk_look(
        &self,
        pos: mw_world::BlockPos,
        held: Option<mw_items::ItemStack>,
    ) -> Option<bool> {
        let core = self.registry().lookup("base:vault_bulk_core")?;
        if self.dim.streamer.world().block(pos) != Some(core) {
            return None;
        }
        match held {
            None => Some(false),
            Some(h) => {
                (self.items().get(h.item).key == crate::arrow_use::ARROW_ITEM).then_some(true)
            }
        }
    }

    /// 联机单品巨库的现状提示；`item` 是指定的物品登记键，没指定为空。
    pub fn bulk_notice(
        &self,
        layers: u32,
        item: &str,
        used: u64,
        cap: u64,
        void_overflow: bool,
    ) -> String {
        let named = self.items().id(item);
        let name = named.map(|id| crate::i18n::item_def_name(self.items().get(id)));
        crate::vault_disks::item_bulk_notice(layers, name.as_deref(), used, cap, void_overflow)
    }

    /// 右键的是单品巨库控制器时，给出指定物品的命令和给玩家的提示。
    ///
    /// 控制器没有窗口：空手或手持带附加数据的物品时命令为空，只提示做法。
    pub fn online_bulk_lock(
        &self,
        pos: mw_world::BlockPos,
        held: Option<mw_items::ItemStack>,
    ) -> Option<(Option<String>, String)> {
        let core = self.registry().lookup("base:vault_bulk_core")?;
        if self.dim.streamer.world().block(pos) != Some(core) {
            return None;
        }
        let held = held.filter(|h| h.data.is_none());
        let Some(stack) = held else {
            return Some((None, crate::i18n::tr("play.vault.bulk_online_hint")));
        };
        let def = self.items().get(stack.item);
        let name = crate::i18n::item_def_name(def);
        let notice = crate::i18n::tr_args("play.vault.bulk_online_asked", &[("name", &name)]);
        Some((Some(def.key.clone()), notice))
    }
}
