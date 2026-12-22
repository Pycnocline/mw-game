//! 盘与盘架在单机里的每帧处理：退还盘与卡、右键插盘、区域封存盘和库网工具。

use crate::vault::VaultNet;
pub use mw_vault_host::{disk_stack, stack_disk, RackUse, DISK_ENTRY};
use mw_world::{BlockAccess, BlockPos};

impl crate::production::Frame<'_> {
    /// 每帧的盘处理：先把上次没放下和刚拆出的盘给玩家，再处理本帧对盘架和封存口的右键。
    pub(crate) fn disk_round(
        &mut self,
        vault: &mut VaultNet,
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
            rack_use(vault, s, at).or_else(|| {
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
