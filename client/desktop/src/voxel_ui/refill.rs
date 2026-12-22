//! 手上这叠用完或工具坏了，从主背包补一叠同样的到原来那格。
//!
//! 只在世界里正在用（按着左键或右键）时补：丢出、窗口里挪走都不算。
//! 补货是两次点选动作，单机交给 `mw-actions`，联机发给服务端。

use mw_items::player::HOTBAR;
use mw_items::{ItemId, PlayerInv};
use mw_play::{Action, InvOp};

/// 松开按键后还算“在用”的时间：联机时服务端扣料的结果要晚几帧到。
const GRACE_SECS: f32 = 1.0;

#[derive(Default)]
pub(super) struct Refill {
    held: Option<(usize, ItemId)>,
    grace: f32,
}

impl Refill {
    /// 每帧看一次；要补时返回两个点选动作。`window` 为真时只忘掉记录。
    pub(super) fn check(
        &mut self,
        inv: &PlayerInv,
        using: bool,
        window: bool,
        dt: f32,
    ) -> Option<[Action; 2]> {
        self.grace = if using {
            GRACE_SECS
        } else {
            (self.grace - dt).max(0.0)
        };
        if window || inv.cursor.0.is_some() {
            self.held = None;
            return None;
        }
        let slot = inv.selected;
        let now = inv.inv.get(slot).map(|s| (slot, s.item));
        let before = std::mem::replace(&mut self.held, now);
        let (at, item) = before?;
        if now.is_some() || at != slot || self.grace <= 0.0 {
            return None;
        }
        let source = (HOTBAR..inv.inv.len()).find(|&i| {
            !inv.locked.contains(&i) && inv.inv.get(i).is_some_and(|s| s.item == item)
        })?;
        let click = |i: usize| {
            Some(Action::Inv(InvOp {
                kind: 0,
                slot: u16::try_from(i).ok()?,
                slot2: 0,
                button: 0,
            }))
        };
        Some([click(source)?, click(slot)?])
    }
}

impl super::VoxelUi {
    /// 帧末调用：单机排进动作队列，联机留给宿主发给服务端。
    pub(super) fn refill_held(&mut self, input: &mw_player::FrameInput, dt: f32) {
        let using = input.use_held || input.use_pressed || input.attack_held;
        let window = self.ui.window_open();
        let Some(actions) = self.refill.check(self.ui.player(), using, window, dt) else {
            return;
        };
        if self.local.online {
            self.local.refill.extend(actions);
        } else {
            self.local.staged.extend(actions);
        }
    }

    /// 联机局取走要发给服务端的补货动作。
    pub(crate) fn take_refill(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.local.refill)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemStack;

    #[test]
    fn refills_only_a_slot_emptied_while_in_use() {
        let (items, _) = mw_play::default_items().unwrap();
        let dirt = items.id("wooden_pick").unwrap();
        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(ItemStack::new(dirt, 1)));
        inv.inv.set(HOTBAR + 3, Some(ItemStack::new(dirt, 1)));
        let mut r = Refill::default();
        assert!(r.check(&inv, true, false, 0.016).is_none());
        inv.inv.set(0, None);
        assert!(r.check(&inv, true, false, 0.016).is_some());
        assert!(r.check(&inv, true, false, 0.016).is_none(), "只补一次");
        // 没在用时变空（丢出、窗口里挪走）不补。
        let mut r = Refill::default();
        inv.inv.set(0, Some(ItemStack::new(dirt, 1)));
        assert!(r.check(&inv, false, false, 0.016).is_none());
        inv.inv.set(0, None);
        assert!(r.check(&inv, false, false, 0.016).is_none());
    }
}
