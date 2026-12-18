//! 体素局里的物品界面：背包、快捷栏、机器窗口、暂停菜单，以及玩家物品的存取，窗口循环只通过这里的方法和界面打交道。

use crate::{gameui::GameUi, storage};

mod chest;
mod label;
use mw_machine_ui::MachineAdapter;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_ui::UiAction;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;

pub struct VoxelUi {
    /// 玩家物品存放的世界目录。
    world: Option<PathBuf>,
    pub ui: GameUi,
    /// 正在显示的机器窗口对应的位置。
    machine: Option<BlockPos>,
    /// 正在显示的箱子窗口对应的位置。
    chest: Option<BlockPos>,
    /// 正在显示的库网终端页对应的位置，和当前的查询条件。
    pub(crate) terminal: Option<(BlockPos, mw_play::VaultFilter)>,
    /// 标签选择器对应的管线位置；应用时对这一整张网络打标。
    label_at: Option<BlockPos>,
}

fn title(game: &VoxelGame, pos: BlockPos) -> String {
    game.block(pos)
        .and_then(|b| game.registry().def(b))
        .map_or_else(|| "机器".to_string(), |d| d.name.clone())
}

impl VoxelUi {
    /// 不绑定存档的界面（测试用）。
    #[cfg(test)]
    pub fn new(game: &VoxelGame) -> Result<Self, String> {
        Self::in_world(game, None)
    }

    /// 读设置和该世界上次的玩家物品；创造背包按体素世界的方块表生成。
    pub fn in_world(game: &VoxelGame, world: Option<PathBuf>) -> Result<Self, String> {
        let (settings, _) = storage::load_settings();
        let mut ui = GameUi::new(settings)?;
        let kit = game.bindings().creative_kit(ui.items(), game.registry());
        ui.set_other_inventory(kit);
        if let Some(text) = storage::load_voxel_player(world.as_deref()) {
            if let Err(e) = ui.restore(&text) {
                eprintln!("玩家物品读取失败，从空背包开始：{e}");
            }
        }
        Ok(Self {
            world,
            ui,
            machine: None,
            chest: None,
            terminal: None,
            label_at: None,
        })
    }

    pub fn save(&self) {
        if let Err(e) = storage::save_voxel_player(self.world.as_deref(), &self.ui.snapshot()) {
            eprintln!("{e}");
        }
    }

    /// 推进一帧。暂停菜单打开时游戏时间不走。右键打开的机器在这里转成机器窗口。
    pub fn frame(&mut self, game: &mut VoxelGame, input: &FrameInput, dt: f32) -> FrameOutput {
        let dt = if self.ui.paused() { 0. } else { dt };
        let mut out = self.ui.with_survival(|s| game.frame_with(input, dt, s));
        if let Some(pos) = out.opened.take() {
            self.open_machine(game, pos);
        }
        self.open_requested_terminal(game, out.opened_vault.take());
        if let Some(pos) = out.chest.take() {
            self.open_chest(game, pos);
        }
        if let Some(req) = out.label.take() {
            self.open_label(game, req.pos, req.tag);
        }
        out
    }

    fn open_machine(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        let name = title(game, pos);
        let ui = &mut self.ui;
        let capacity = ui.player.inv.len();
        let shown = game.industry().with_machine(pos, |m| {
            let adapter = MachineAdapter::new(m, ui.items(), &name);
            ui.ui.open_machine(&adapter, capacity);
            adapter.finish()
        });
        if shown.is_some() {
            self.machine = Some(pos);
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 画一帧界面。机器窗口打开时借出那台机器，帧末把变化写回。
    pub fn run(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: egui::RawInput,
        extra: &dyn Fn(&egui::Context),
    ) -> egui::FullOutput {
        let mut raw = Some(raw);
        if let Some(full) = self.run_chest(game, ctx, &mut raw, extra) {
            return full;
        }
        if let (true, Some(pos)) = (self.ui.machine_open(), self.machine) {
            let name = title(game, pos);
            let ui = &mut self.ui;
            let ran = game.industry().with_machine(pos, |m| {
                let mut adapter = MachineAdapter::new(m, ui.items(), &name);
                let input = raw.take().unwrap_or_default();
                let full = ctx.run(input, |c| {
                    ui.run_with(c, Some(&mut adapter));
                    extra(c);
                });
                (full, adapter.finish())
            });
            match ran {
                Some((full, refund)) => {
                    self.ui.with_survival(|s| s.give_all(refund));
                    return full;
                }
                None => {
                    // 机器在窗口开着时被拆了。
                    self.machine = None;
                    self.ui.ui.close();
                    self.ui.notify(UiAction::Closed);
                }
            }
        }
        let ui = &mut self.ui;
        ctx.run(raw.take().unwrap_or_default(), |c| {
            ui.run(c);
            extra(c);
        })
    }

    /// 取走界面产生的动作。丢出的物品放回背包，窗口关闭后忘掉机器位置。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        let actions = self.ui.take_actions();
        for a in &actions {
            match a {
                UiAction::Drop(stack) => {
                    self.ui.with_survival(|s| s.give_all([*stack]));
                }
                UiAction::Closed => {
                    (self.machine, self.chest) = (None, None);
                    self.terminal = None;
                }
                _ => {}
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    mod open;
    use super::*;
    use mw_stream::StreamConfig;
    use mw_ui::TagChoice;

    fn game() -> VoxelGame {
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
        g
    }

    fn escape_free() -> egui::RawInput {
        egui::RawInput::default()
    }

    fn sized(mut raw: egui::RawInput) -> egui::RawInput {
        raw.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        ));
        raw
    }

    fn escape() -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_machine_opens_in_a_window_and_esc_closes_it() {
        let mut g = game();
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        let press = g.registry().lookup("base:press").unwrap();
        g.set_block(at, press);
        g.frame(&FrameInput::default(), 0.016);
        assert!(g.industry().is_machine(at), "放下的压机成了机器");
        let mut vui = VoxelUi::new(&g).unwrap();
        let ctx = egui::Context::default();
        // 先跑一帧让界面知道窗口尺寸，之后尺寸不变，窗口不会被重排关掉。
        vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
        vui.open_machine(&mut g, at);
        assert!(vui.ui.machine_open());
        assert!(vui.take_actions().contains(&UiAction::Opened));
        vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
        assert!(vui.ui.machine_open(), "窗口保持打开");
        vui.run(&mut g, &ctx, sized(escape()), &|_| {});
        assert!(!vui.ui.machine_open());
        assert!(vui.take_actions().contains(&UiAction::Closed));
    }

    #[test]
    fn breaking_the_machine_under_an_open_window_closes_it() {
        let mut g = game();
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        g.set_block(at, g.registry().lookup("base:press").unwrap());
        g.frame(&FrameInput::default(), 0.016);
        let mut vui = VoxelUi::new(&g).unwrap();
        vui.open_machine(&mut g, at);
        g.set_block(at, mw_world::AIR);
        g.frame(&FrameInput::default(), 0.016);
        vui.run(
            &mut g,
            &egui::Context::default(),
            Default::default(),
            &|_| {},
        );
        assert!(!vui.ui.machine_open());
    }

    #[test]
    fn the_label_picker_tags_the_whole_conduit_network() {
        let mut g = game();
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        let id = g.registry().lookup("base:pipe_t0").unwrap();
        g.set_block(at, id);
        g.set_block(BlockPos::new(at.x + 1, at.y, at.z), id);
        let mut vui = VoxelUi::new(&g).unwrap();
        vui.open_label(&g, at, 5);
        assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Label(_)));
        let pick = TagChoice {
            tag: 5,
            name: "铁线".into(),
            icon: Some(2),
            color: None,
        };
        let note = vui.apply_tag(&mut g, pick);
        assert!(note.contains("已给 2 段"), "{note}");
        assert_eq!(g.pick_tag(at), Some(5));
        assert_eq!(g.conduits().looks().name(5), "铁线");
        assert_eq!(
            vui.apply_tag(&mut g, TagChoice::default()),
            "",
            "没有目标就不动"
        );
    }

    #[test]
    fn a_chest_opens_in_a_window_and_closes_when_broken() {
        let mut g = game();
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        g.set_block(at, g.registry().lookup("base:chest").unwrap());
        let mut vui = VoxelUi::new(&g).unwrap();
        let ctx = egui::Context::default();
        vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
        vui.open_chest(&mut g, at);
        assert!(vui.ui.machine_open());
        assert!(vui.take_actions().contains(&UiAction::Opened));
        vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
        assert!(vui.ui.machine_open(), "窗口保持打开");
        g.set_block(at, mw_world::AIR);
        g.frame(&FrameInput::default(), 0.016);
        vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
        assert!(!vui.ui.machine_open(), "箱子被拆，窗口关掉");
    }
}
