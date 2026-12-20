//! 单机状态与域状态之间的搬运：背包与箱子装进域状态，提交后写回原处。

use super::LOCAL_PLAYER;
use crate::chests::{Chests, SharedChest};
use crate::survival::{Mode, Survival};
use glam::Vec3;
use mw_items::{Cursor, Inventory, ItemRegistry, ItemStack, PlayerInv};
use mw_mod_containers::{Chest as DomainChest, Containers};
use mw_mod_player::{Mode as DomainMode, PlayerCore, PlayersState, Pose};
use mw_world::{BlockPos, World};
use std::sync::Arc;

fn domain_mode(m: Mode) -> DomainMode {
    match m {
        Mode::Survival => DomainMode::Survival,
        Mode::Creative => DomainMode::Creative,
    }
}

/// 把一堆物品换到另一份物品表的编号与数据句柄，物品或数据在目标表里找不到则为 `None`。
fn convert(stack: ItemStack, from: &ItemRegistry, to: &ItemRegistry) -> Option<ItemStack> {
    crate::container_edits::transfer(stack, from, to)
}

fn convert_opt(
    stack: Option<ItemStack>,
    from: &ItemRegistry,
    to: &ItemRegistry,
) -> Option<Option<ItemStack>> {
    match stack {
        Some(s) => convert(s, from, to).map(Some),
        None => Some(None),
    }
}

fn convert_slots(inv: &Inventory, from: &ItemRegistry, to: &ItemRegistry) -> Option<Inventory> {
    let mut out = Inventory::new(inv.len());
    for (i, s) in inv.slots().iter().enumerate() {
        out.set(i, convert_opt(*s, from, to)?);
    }
    Some(out)
}

/// 整个背包换表。两份表是同一个对象时直接复制。
pub(crate) fn convert_inv(
    inv: &PlayerInv,
    from: &ItemRegistry,
    to: &ItemRegistry,
) -> Option<PlayerInv> {
    if std::ptr::eq(from, to) {
        return Some(inv.clone());
    }
    let mut out = inv.clone();
    out.inv = convert_slots(&inv.inv, from, to)?;
    out.upgrades = convert_slots(&inv.upgrades, from, to)?;
    out.back = convert_slots(&inv.back, from, to)?;
    out.pack = convert_slots(&inv.pack, from, to)?;
    out.off = convert_slots(&inv.off, from, to)?;
    out.cursor = Cursor(convert_opt(inv.cursor.0, from, to)?);
    Some(out)
}

/// 本机玩家的域状态：当前背包取自借来的 `Survival`，位姿取自本帧眼位。
pub(crate) fn open_players(
    s: &Survival<'_>,
    items: &Arc<ItemRegistry>,
    eye: Vec3,
) -> Option<PlayersState> {
    let feet = eye.y - mw_player::PlayerConfig::default().eye_height;
    let pose = Pose {
        pos: [f64::from(eye.x), f64::from(feet), f64::from(eye.z)],
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut core = PlayerCore::new(pose);
    core.mode = domain_mode(s.mode);
    *core.inv_mut(core.mode) = convert_inv(s.inv, s.items, items)?;
    let mut players = PlayersState::new(items.clone());
    players.insert(LOCAL_PLAYER, core, 0);
    Some(players)
}

/// 域状态里的当前背包写回借来的背包。无法还原（物品不在借用方的表里）时保持原样并返回假。
pub(crate) fn close_players(
    players: &PlayersState,
    items: &ItemRegistry,
    s: &mut Survival<'_>,
) -> bool {
    let Some(core) = players.core(LOCAL_PLAYER) else {
        return false;
    };
    let Some(back) = convert_inv(core.active(), items, s.items) else {
        return false;
    };
    if *s.inv != back {
        *s.inv = back;
    }
    true
}

/// 把 `pos` 的箱子装进一份只含它的域容器状态。`create` 为真时箱子还没实例化就先建一个。
pub(crate) fn open_boxes(
    chests: &mut Chests,
    world: &World,
    items: &Arc<ItemRegistry>,
    pos: BlockPos,
    create: bool,
) -> (Containers, Option<SharedChest>) {
    let mut boxes = Containers::new(items.clone());
    let shared = if create {
        chests.chest_at(world, pos)
    } else {
        chests
            .entries()
            .get(&pos)
            .filter(|_| chests.is_chest(world, pos))
            .cloned()
    };
    if let Some(shared) = &shared {
        let chest = shared.read().unwrap_or_else(|e| e.into_inner());
        let slots = chest.slots().to_vec();
        boxes.insert(
            [pos.x, pos.y, pos.z],
            DomainChest::from_slots(slots, items.clone()),
        );
    }
    (boxes, shared)
}

/// 域容器提交后的内容写回单机箱子；容器被移除则清空所有格。
pub(crate) fn sync_box(boxes: &Containers, shared: &SharedChest, pos: BlockPos) {
    let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
    let after: Vec<Option<ItemStack>> = match boxes.get([pos.x, pos.y, pos.z]) {
        Some(c) => c.slots().to_vec(),
        None => vec![None; chest.slots().len()],
    };
    if chest.slots() != after.as_slice() {
        chest.slots = after;
    }
}
