//! 单机窗口：界面照常在本地预测，帧末把预测撤销，改由 `mw-actions` 提交并以权威结果为准。
//!
//! 每帧画界面前取一份背包与箱格快照；画完后取走格子操作并翻成动作（见 `window_ops`）。
//! 全部翻得了、且预测只动了背包主格、光标和箱格，就把这些撤销回快照，动作进队列，
//! 下一帧开头由 `base:actions` 钩子按到达序提交。只要有一条翻不了、或预测碰了别的字段
//! （合成格、升级槽、副手、背部槽、收纳包、锁定标记……），就保留预测，仍走原来的直接写路径。
//! 联机时这些记录由 `remote_inv` 发给服务端，本模块不介入。

use super::window_ops::translate;
use super::VoxelUi;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{VoxelGame, FURNACE_SLOTS};
use mw_world::BlockPos;

/// 画界面前的快照。
pub(super) struct Pre {
    inv: PlayerInv,
    chest: Option<(BlockPos, Vec<Option<ItemStack>>)>,
}

/// 单机窗口的预测快照与已翻译、等下一帧提交的动作。
#[derive(Default)]
pub(super) struct Local {
    pre: Option<Pre>,
    staged: Vec<mw_play::Action>,
}

/// 预测只许动这两处（主格与光标）之外的背包字段不变。
fn only_covered_changed(pre: &PlayerInv, post: &PlayerInv) -> bool {
    let mut probe = post.clone();
    probe.inv = pre.inv.clone();
    probe.cursor = pre.cursor;
    probe == *pre
}

impl VoxelUi {
    /// 画界面前调用：窗口开着就记下快照。
    pub(super) fn snapshot_window(&mut self, game: &mut VoxelGame) {
        self.local.pre = None;
        if !self.ui.window_open() {
            return;
        }
        let chest = self.container_pos().and_then(|pos| {
            let slots = if self.chest.is_some() {
                let shared = game.chest_at(pos)?;
                let chest = shared.read().unwrap_or_else(|e| e.into_inner());
                chest.slots().to_vec()
            } else {
                let shared = game.furnace_at(pos)?;
                let f = shared.read().unwrap_or_else(|e| e.into_inner());
                (0..FURNACE_SLOTS).map(|i| f.slot(i)).collect()
            };
            Some((pos, slots))
        });
        self.local.pre = Some(Pre {
            inv: self.ui.player().clone(),
            chest,
        });
    }

    /// 单机每帧画完界面后调用：能翻成动作的格子操作撤销预测并排队，其余保留预测。
    pub fn stage_window_ops(&mut self, game: &mut VoxelGame) {
        let ops = self.ui.take_slot_ops();
        let Some(pre) = self.local.pre.take() else {
            return;
        };
        if ops.is_empty() {
            return;
        }
        let Some(actions) = translate(&ops, self.window()) else {
            return;
        };
        if actions.is_empty() || !only_covered_changed(&pre.inv, self.ui.player()) {
            return;
        }
        // 撤销预测：背包与箱格回到快照，由动作按规则重做。
        let restored = pre.inv.clone();
        self.ui.with_survival(|s| *s.inv = restored);
        if let Some((pos, slots)) = pre.chest {
            if self.chest.is_some() {
                let Some(shared) = game.chest_at(pos) else {
                    return;
                };
                let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
                if !chest.restore_slots(slots) {
                    return;
                }
            } else {
                // 熔炉只换槽内物品，燃烧状态由模拟步推进，不在预测里。
                let Some(shared) = game.furnace_at(pos) else {
                    return;
                };
                let mut f = shared.write().unwrap_or_else(|e| e.into_inner());
                for (i, stack) in slots.into_iter().enumerate() {
                    f.set_slot(i, stack, u32::MAX);
                }
            }
        }
        self.local.staged.extend(actions);
    }

    /// 帧开头调用：把排队的动作交给游戏，并取走上一批的结果，被拒的写进诊断日志。
    pub(super) fn submit_staged(&mut self, game: &mut VoxelGame) {
        for action in self.local.staged.drain(..) {
            game.queue_action(action);
        }
        for res in game.take_action_results() {
            if let Err(e) = res.outcome {
                crate::diag::log(
                    mw_telemetry::Level::Info,
                    "voxel_ui",
                    &format!("窗口动作被拒绝：{:?} {e:?}", res.action),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemStack;
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_OTHER};
    use mw_ui::slots::Region;
    use mw_world::BlockRegistry;

    fn setup() -> (VoxelGame, VoxelUi, BlockPos) {
        setup_with("base:chest")
    }

    fn setup_with(block: &str) -> (VoxelGame, VoxelUi, BlockPos) {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
        for _ in 0..300 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        g.set_block(at, g.registry().lookup(block).unwrap());
        g.frame(&FrameInput::default(), 0.016);
        let vui = VoxelUi::new(&g).unwrap();
        (g, vui, at)
    }

    fn dirt(vui: &VoxelUi, n: u32) -> ItemStack {
        ItemStack::new(vui.ui.items().id("dirt").unwrap(), n)
    }

    fn push_op(vui: &mut VoxelUi, op: SlotOp) {
        match &mut vui.ui.ui.screen {
            mw_ui::Screen::Machine(s) => s.panel.ops.push(op),
            mw_ui::Screen::Inventory(s) => s.panel.ops.push(op),
            _ => {}
        }
    }

    fn click(region: Region, kind: u8) -> SlotOp {
        SlotOp {
            region,
            kind,
            slot: 0,
            slot2: 0,
            button: 0,
            count: 0,
        }
    }

    /// 模拟界面的预测：箱格 0 的整堆拿到光标，并记一条左键点选。
    fn predict_pick_up(g: &mut VoxelGame, vui: &mut VoxelUi, at: BlockPos, stack: ItemStack) {
        g.chest_at(at).unwrap().write().unwrap().set_slot(0, None);
        vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
        push_op(vui, click(Region::Machine, KIND_CLICK));
    }

    #[test]
    fn a_clean_chest_click_is_undone_then_redone_by_the_action() {
        let (mut g, mut vui, at) = setup();
        let stack = dirt(&vui, 8);
        g.chest_at(at)
            .unwrap()
            .write()
            .unwrap()
            .set_slot(0, Some(stack));
        vui.open_chest(&mut g, at);
        vui.snapshot_window(&mut g);
        predict_pick_up(&mut g, &mut vui, at, stack);
        vui.stage_window_ops(&mut g);
        let slot = |g: &mut VoxelGame| g.chest_at(at).unwrap().read().unwrap().slots()[0];
        assert_eq!(slot(&mut g), Some(stack), "预测被撤销，箱子回到原样");
        assert_eq!(vui.ui.player().cursor.0, None);
        assert_eq!(vui.local.staged.len(), 1);
        for _ in 0..3 {
            vui.frame(&mut g, &FrameInput::default(), 0.05);
        }
        assert_eq!(slot(&mut g), None, "动作把整堆交给了光标");
        assert_eq!(vui.ui.player().cursor.0, Some(stack));
        assert!(vui.local.staged.is_empty());
    }

    #[test]
    fn an_untranslatable_operation_keeps_the_prediction() {
        let (mut g, mut vui, at) = setup();
        let stack = dirt(&vui, 8);
        g.chest_at(at)
            .unwrap()
            .write()
            .unwrap()
            .set_slot(0, Some(stack));
        vui.open_chest(&mut g, at);
        vui.snapshot_window(&mut g);
        predict_pick_up(&mut g, &mut vui, at, stack);
        push_op(&mut vui, click(Region::Player, KIND_OTHER));
        vui.stage_window_ops(&mut g);
        assert!(vui.local.staged.is_empty());
        assert_eq!(vui.ui.player().cursor.0, Some(stack), "预测原样保留");
        assert_eq!(g.chest_at(at).unwrap().read().unwrap().slots()[0], None);
    }

    #[test]
    fn a_prediction_that_touched_other_fields_keeps_the_prediction() {
        let (mut g, mut vui, at) = setup();
        let stack = dirt(&vui, 8);
        g.chest_at(at)
            .unwrap()
            .write()
            .unwrap()
            .set_slot(0, Some(stack));
        vui.open_chest(&mut g, at);
        vui.snapshot_window(&mut g);
        predict_pick_up(&mut g, &mut vui, at, stack);
        vui.ui.with_survival(|s| s.inv.off.set(0, Some(stack)));
        vui.stage_window_ops(&mut g);
        assert!(vui.local.staged.is_empty());
        assert_eq!(vui.ui.player().off.get(0), Some(stack));
    }

    #[test]
    fn a_main_grid_click_in_the_inventory_window_goes_through_the_action_too() {
        let (mut g, mut vui, _) = setup();
        let stack = dirt(&vui, 5);
        vui.ui.with_survival(|s| s.inv.inv.set(3, Some(stack)));
        vui.ui.ui.open_inventory(false);
        vui.snapshot_window(&mut g);
        // 预测：左键点第 3 格，整堆拿到光标。
        vui.ui.with_survival(|s| {
            s.inv.inv.set(3, None);
            s.inv.cursor.0 = Some(stack);
        });
        let mut op = click(Region::Player, KIND_CLICK);
        op.slot = 3;
        push_op(&mut vui, op);
        vui.stage_window_ops(&mut g);
        assert_eq!(vui.ui.player().inv.get(3), Some(stack), "预测被撤销");
        assert_eq!(vui.local.staged.len(), 1);
        for _ in 0..3 {
            vui.frame(&mut g, &FrameInput::default(), 0.05);
        }
        assert_eq!(vui.ui.player().inv.get(3), None);
        assert_eq!(vui.ui.player().cursor.0, Some(stack));
    }

    #[test]
    fn a_fuel_click_in_the_furnace_window_goes_through_the_container_domain() {
        let (mut g, mut vui, at) = setup_with("base:furnace");
        let coal = ItemStack::new(vui.ui.items().id("coal").unwrap(), 4);
        vui.ui.with_survival(|s| s.inv.cursor.0 = Some(coal));
        vui.open_furnace(&mut g, at);
        vui.snapshot_window(&mut g);
        // 预测：左键点燃料格（2 号），光标上的煤放进去。
        g.furnace_at(at)
            .unwrap()
            .write()
            .unwrap()
            .set_slot(2, Some(coal), 64);
        vui.ui.with_survival(|s| s.inv.cursor.0 = None);
        let mut op = click(Region::Machine, KIND_CLICK);
        op.slot = 2;
        push_op(&mut vui, op);
        vui.stage_window_ops(&mut g);
        let fuel = |g: &mut VoxelGame| g.furnace_at(at).unwrap().read().unwrap().fuel;
        assert_eq!(fuel(&mut g), None, "预测被撤销");
        assert_eq!(vui.ui.player().cursor.0, Some(coal));
        for _ in 0..3 {
            vui.frame(&mut g, &FrameInput::default(), 0.05);
        }
        assert_eq!(fuel(&mut g), Some(coal), "动作把煤放进了燃料槽");
        assert_eq!(vui.ui.player().cursor.0, None);
    }
}
