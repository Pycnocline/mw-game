//! 盘与盘架在单机里的每帧处理：退还盘与卡、右键插盘、区域封存盘和库网工具。

use crate::vault::VaultNet;
use mw_vault::media::Medium;
pub use mw_vault_host::{disk_stack, stack_disk, PortUse, RackUse, DISK_ENTRY};
use mw_world::{BlockAccess, BlockPos};

impl crate::production::Frame<'_> {
    /// 每帧的盘处理：先把上次没放下和刚拆出的盘给玩家，再处理本帧对盘架和封存口的右键。
    pub(crate) fn disk_round(
        &mut self,
        vault: &mut VaultNet,
        factory: Option<&mut mw_factory_host::FactoryState>,
        s: &mut crate::survival::Survival<'_>,
        action: Option<mw_player::UseAction>,
        target: Option<mw_player::Hit>,
        pressed: bool,
    ) -> Option<String> {
        let mut disks = vault.reap_loaded(s.items, |p| self.streamer.world().block(p).is_some());
        let cards = vault.reap_cards(s.items, self.streamer.world());
        disks.extend(cards);
        let left = s.give_all(disks);
        vault.park_disks(s.items, left);
        let on_block = match action {
            Some(mw_player::UseAction::Use(c)) => Some(BlockPos::new(c.x, c.y, c.z)),
            _ => None,
        };
        let tool = target
            .filter(|_| pressed)
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        let from_block = on_block.and_then(|at| {
            rack_use(vault, s, at)
                .or_else(|| {
                    let world = self.streamer.world();
                    fluid_port_use(vault, factory, s, world, self.registry, at)
                        .or_else(|| port_use(vault, s, world, self.registry, at))
                })
                .or_else(|| {
                    crate::vault_region::region_use(self.streamer.world_mut(), self.registry, s, at)
                })
        });
        from_block.or_else(|| self.tool_round(vault, s, tool?))
    }
}

/// 玩家右键盘架：插盘、取盘并给出提示。手持的盘在插入后扣一张（创造模式不扣）。
fn rack_use(
    vault: &mut VaultNet,
    s: &mut crate::survival::Survival<'_>,
    pos: BlockPos,
) -> Option<String> {
    if vault.bulk_view(pos).is_some() {
        return Some(bulk_use(vault, s, pos));
    }
    // 空手右键开驱动器窗口，取盘在窗口里做，这里不再直接弹出最后一张。
    let held = s.inv.held()?;
    match vault.use_rack(pos, Some(held), s.items) {
        RackUse::Nothing => None,
        RackUse::Full => Some(crate::i18n::tr("play.vault.rack_full")),
        RackUse::Inserted => {
            if s.mode == crate::survival::Mode::Survival {
                s.inv.inv.take_from(s.inv.selected, 1);
            }
            Some(crate::i18n::tr("play.vault.disk_inserted"))
        }
        RackUse::Ejected(stack) => {
            let left = s.give_all([stack]);
            vault.park_disks(s.items, left);
            Some(crate::i18n::tr("play.vault.disk_ejected"))
        }
    }
}

/// 右键巨库控制器：手持物品时指定物品巨库收哪一种，并说明现状。
fn bulk_use(vault: &mut VaultNet, s: &crate::survival::Survival<'_>, pos: BlockPos) -> String {
    let wrench = s
        .inv
        .held()
        .is_some_and(|h| s.items.get(h.item).key == crate::arrow_use::ARROW_ITEM);
    let held = s.inv.held().filter(|h| h.data.is_none() && !wrench);
    let item_vault = vault
        .bulk_view(pos)
        .is_some_and(|v| v.medium == Medium::Item);
    if wrench && item_vault {
        vault.bulk_toggle_void(pos);
    }
    let refused = held.is_some_and(|h| item_vault && !vault.bulk_lock(pos, Some(h.item.0)));
    let Some(view) = vault.bulk_view(pos) else {
        return String::new();
    };
    if refused {
        return crate::i18n::tr("play.vault.bulk_busy");
    }
    if view.medium == Medium::Fluid {
        let (layers, used) = (view.layers.to_string(), grouped(view.used));
        let cap = grouped(view.capacity);
        let args = [("layers", &*layers), ("used", &used), ("cap", &cap)];
        return crate::i18n::tr_args("play.vault.bulk_fluid", &args);
    }
    let name = view
        .locked
        .map(|k| crate::i18n::item_def_name(s.items.get(mw_items::ItemId(k))));
    item_bulk_notice(
        view.layers,
        name.as_deref(),
        view.used,
        view.capacity,
        view.void_overflow,
    )
}

/// 物品巨库的现状；`name` 是指定的物品名称。单机和联机共用。
pub(crate) fn item_bulk_notice(
    layers: u32,
    name: Option<&str>,
    used: u64,
    cap: u64,
    void_overflow: bool,
) -> String {
    let (layers, used, cap) = (layers.to_string(), grouped(used), grouped(cap));
    let args = [
        ("layers", &*layers),
        ("used", &used),
        ("cap", &cap),
        ("name", name.unwrap_or("")),
    ];
    let Some(_) = name else {
        return crate::i18n::tr_args("play.vault.bulk_unset", &args);
    };
    let state = if void_overflow {
        crate::i18n::tr("play.vault.bulk_void_on")
    } else {
        crate::i18n::tr("play.vault.bulk_void_off")
    };
    format!(
        "{}{state}",
        crate::i18n::tr_args("play.vault.bulk_item", &args)
    )
}

/// 带千位分隔的数字。
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 空手右键挨着储罐的导出口：换下一种要送的液体。
fn fluid_port_use(
    vault: &mut VaultNet,
    factory: Option<&mut mw_factory_host::FactoryState>,
    s: &crate::survival::Survival<'_>,
    world: &mw_world::World,
    registry: &dyn mw_world::BlockRegistry,
    pos: BlockPos,
) -> Option<String> {
    let name = registry.def(world.block(pos)?)?.name.as_str();
    if name != "base:vault_port_out" || s.inv.held().is_some() {
        return None;
    }
    let factory = factory?;
    Some(match vault.cycle_port_fluid(pos, (&mut *factory, world))? {
        Some(fluid) => {
            let fluid = crate::vault::fluid_display(Some(factory), fluid);
            crate::i18n::tr_args("play.vault.port_fluid_set", &[("fluid", &fluid)])
        }
        None => crate::i18n::tr("play.vault.port_fluid_off"),
    })
}

/// 玩家右键导入口或导出口：手持物品指定导出种类，不消耗手上的物品。
fn port_use(
    vault: &mut VaultNet,
    s: &crate::survival::Survival<'_>,
    world: &mw_world::World,
    registry: &dyn mw_world::BlockRegistry,
    pos: BlockPos,
) -> Option<String> {
    let name = registry.def(world.block(pos)?)?.name.as_str();
    let held = s.inv.held().map(|stack| stack.item);
    let named = |item| crate::i18n::item_def_name(s.items.get(item));
    let say = |key: &str, item| crate::i18n::tr_args(key, &[("item", &named(item))]);
    Some(match vault.use_port(pos, name, held) {
        PortUse::Nothing => return None,
        PortUse::Import => crate::i18n::tr("play.vault.port_import"),
        PortUse::Set(item) => say("play.vault.port_set", item),
        PortUse::Cleared => crate::i18n::tr("play.vault.port_cleared"),
        PortUse::Shows(Some(item)) => say("play.vault.port_shows", item),
        PortUse::Shows(None) => crate::i18n::tr("play.vault.port_empty"),
        PortUse::Signal(watch) => {
            let item = watch.map(|w| named(w.0));
            signal_notice(item, watch.map_or(0, |w| w.1), watch.map_or(0, |w| w.2))
        }
    })
}

/// 库存信号口现状的提示；`item` 是在看的物品名称。
pub(crate) fn signal_notice(item: Option<String>, target: u32, level: u8) -> String {
    let Some(item) = item else {
        return crate::i18n::tr("play.vault.signal_empty");
    };
    let (target, level) = (target.to_string(), level.to_string());
    let args = [("item", &*item), ("target", &target), ("level", &level)];
    crate::i18n::tr_args("play.vault.signal_shows", &args)
}
