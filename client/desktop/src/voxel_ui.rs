//! 体素局里的物品界面：背包、快捷栏、箱子、暂停菜单，以及按特性装配的机器/标签/库网窗口。

use crate::{gameui::GameUi, storage};

mod chest;
mod furnace;
#[cfg(feature = "factory")]
mod label;
#[cfg(feature = "factory")]
mod machine;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_ui::{i18n::tr, UiAction};
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;

pub struct VoxelUi {
    /// 玩家物品存放的世界目录。
    world: Option<PathBuf>,
    pub ui: GameUi,
    /// 正在显示的机器窗口对应的位置。
    #[cfg(feature = "factory")]
    machine: Option<BlockPos>,
    /// 正在显示的箱子窗口对应的位置。
    chest: Option<BlockPos>,
    /// 正在显示的底座熔炉窗口对应的位置。
    furnace: Option<BlockPos>,
    /// 正在显示的库网终端页对应的位置，和当前的查询条件。
    #[cfg(feature = "vault")]
    pub(crate) terminal: Option<(BlockPos, mw_play::VaultFilter)>,
    /// 标签选择器对应的管线位置；应用时对这一整张网络打标。
    #[cfg(feature = "factory")]
    label_at: Option<BlockPos>,
    /// 打开界面时产生的告警（例如损坏 `player.json`），交由窗口循环推入 HUD 队列。
    startup_notices: Vec<String>,
}

pub(super) fn title(game: &VoxelGame, pos: BlockPos) -> String {
    game.block(pos)
        .and_then(|b| game.registry().def(b))
        .map_or_else(|| tr("desk.vui.container"), |d| d.name.clone())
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
        let mut ui = GameUi::with_catalog(settings, game.shared_catalog());
        let kit = game.bindings().creative_kit(ui.items(), game.registry());
        ui.set_other_inventory(kit);
        let msg = storage::restore_voxel_player(world.as_deref(), |text| ui.restore(text))?;
        if let Some(m) = &msg {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_ui", m);
            eprintln!("{m}");
        }
        let startup_notices = msg.into_iter().collect();
        Ok(Self {
            world,
            ui,
            #[cfg(feature = "factory")]
            machine: None,
            chest: None,
            furnace: None,
            #[cfg(feature = "vault")]
            terminal: None,
            #[cfg(feature = "factory")]
            label_at: None,
            startup_notices,
        })
    }

    /// 取出初始化期间产生的告警（例如 `player.json` 损坏并已保留原件）。
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.startup_notices)
    }

    /// 保存玩家背包和游戏模式；写盘失败时返回错误供 HUD 告警展示。
    pub fn save(&self) -> Result<(), String> {
        storage::save_voxel_player(self.world.as_deref(), &self.ui.snapshot())
    }

    /// 推进一帧。暂停菜单打开时游戏时间不走。
    pub fn frame(&mut self, game: &mut VoxelGame, input: &FrameInput, dt: f32) -> FrameOutput {
        let dt = if self.ui.paused() { 0. } else { dt };
        let mut out = self.ui.with_survival(|s| game.frame_with(input, dt, s));
        #[cfg(feature = "factory")]
        if let Some(pos) = out.opened.take() {
            self.open_machine(game, pos);
        }
        #[cfg(feature = "vault")]
        self.open_requested_terminal(game, out.opened_vault.take());
        self.open_chest_or_bench(game, &mut out);
        if let Some(pos) = out.furnace.take() {
            self.open_furnace(game, pos);
        }
        #[cfg(feature = "factory")]
        if let Some(req) = out.label.take() {
            self.open_label(game, req.pos, req.tag);
        }
        out
    }

    /// 画一帧界面。箱子或机器窗口打开时借出对应容器，帧末把变化写回。
    pub fn run(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: egui::RawInput,
        extra: &dyn Fn(&egui::Context),
    ) -> egui::FullOutput {
        let mut raw = Some(raw);
        if let Some(full) = self.run_furnace(game, ctx, &mut raw, extra) {
            return full;
        }
        if let Some(full) = self.run_chest(game, ctx, &mut raw, extra) {
            return full;
        }
        #[cfg(feature = "factory")]
        if let Some(full) = self.run_machine(game, ctx, &mut raw, extra) {
            return full;
        }
        let ui = &mut self.ui;
        ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run(c);
            extra(c);
        })
    }

    /// 取走界面产生的动作。窗口关闭后忘掉目标位置，丢出的物品由调用方扔进世界。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        let actions = self.ui.take_actions();
        if actions.contains(&UiAction::Closed) {
            #[cfg(feature = "factory")]
            {
                self.machine = None;
            }
            self.chest = None;
            self.furnace = None;
            #[cfg(feature = "vault")]
            {
                self.terminal = None;
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "factory")]
    mod open;
    use super::*;
    use mw_stream::StreamConfig;
    #[cfg(feature = "factory")]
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

    #[cfg(feature = "factory")]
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

    #[cfg(feature = "factory")]
    #[test]
    fn a_machine_opens_in_a_window_and_esc_closes_it() {
        let mut g = game();
        let feet = g.player().body.pos;
        let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
        let press = g.registry().lookup("base:press").unwrap();
        g.set_block(at, press);
        g.frame(&FrameInput::default(), 0.016);
        assert!(
            g.industry().is_some_and(|i| i.is_machine(at)),
            "放下的压机成了机器"
        );
        let mut vui = VoxelUi::new(&g).unwrap();
        let ctx = egui::Context::default();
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

    #[cfg(feature = "factory")]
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

    #[cfg(feature = "factory")]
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
        assert_eq!(g.conduits().unwrap().looks().name(5), "铁线");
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
