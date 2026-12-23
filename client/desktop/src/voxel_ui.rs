//! 体素局里的物品界面：背包、快捷栏、箱子、暂停菜单，以及按特性装配的机器/标签/库网窗口。

use crate::{gameui::GameUi, storage};

mod casting;
mod chest;
#[cfg(feature = "factory")]
mod controller;
#[cfg(feature = "factory")]
mod covers;
mod disposal;
mod frame;
#[cfg(feature = "factory")]
mod frequency;
mod furnace;
#[cfg(feature = "factory")]
mod hall_print;
#[cfg(feature = "factory")]
mod label;
mod locks;
#[cfg(feature = "factory")]
mod machine;
mod refill;
mod restore;
#[cfg(feature = "factory")]
mod route;
#[cfg(feature = "factory")]
mod script;
#[cfg(feature = "factory")]
mod site;
#[cfg(feature = "factory")]
mod site_gaps;
#[cfg(feature = "factory")]
mod site_research;
#[cfg(feature = "factory")]
mod site_rig;
#[cfg(feature = "factory")]
mod site_station;
#[cfg(feature = "factory")]
mod site_tone;
#[cfg(feature = "factory")]
mod sorter;
#[cfg(feature = "factory")]
mod structure;
#[cfg(feature = "factory")]
mod tank;
mod title;
mod trade;
mod window_commit;
mod window_ops;
#[cfg(feature = "factory")]
pub use machine::MachineCmd;
use mw_play::VoxelGame;
#[cfg(test)]
use mw_player::FrameInput;
use mw_ui::UiAction;
use mw_world::BlockPos;
#[cfg(test)]
use mw_world::BlockRegistry;
use title::title;
pub use window_ops::translate_each;

pub struct VoxelUi {
    lock: locks::LockPanel,
    #[cfg(feature = "factory")]
    controller: controller::Panel,
    #[cfg(feature = "factory")]
    script: script::Panel,
    /// 正在显示的砂床窗口。
    casting: Option<casting::Open>,
    trading: Option<trade::Open>,
    pub ui: GameUi,
    /// 正在显示的机器窗口对应的位置。
    #[cfg(feature = "factory")]
    machine: Option<BlockPos>,
    /// 联机局里正在显示的机器窗口，内容以服务端为准。
    #[cfg(feature = "factory")]
    remote_machine: Option<machine::RemoteMachine>,
    /// 正在显示的箱子窗口对应的位置。
    chest: Option<BlockPos>,
    refill: refill::Refill,
    /// 正在显示的底座熔炉窗口对应的位置。
    furnace: Option<BlockPos>,
    /// 正在显示的库网终端页对应的位置，和当前的查询条件。
    #[cfg(feature = "vault")]
    pub(crate) terminal: Option<(BlockPos, mw_play::VaultFilter)>,
    #[cfg(feature = "vault")]
    pub(crate) online_terminal: crate::voxel_vault::OnlineTerminal,
    /// 正在显示的磁盘驱动器窗口对应的盘架位置。
    #[cfg(feature = "vault")]
    pub(crate) drive: Option<BlockPos>,
    #[cfg(feature = "vault")]
    pub(crate) cabinet: Option<BlockPos>,
    #[cfg(feature = "vault")]
    pub(crate) cards: Option<crate::voxel_pattern::CardWindow>,
    /// 标签选择器对应的管线位置；应用时对这一整张网络打标。
    #[cfg(feature = "factory")]
    label_at: Option<BlockPos>,
    /// 名单窗口对应的分拣管位置和它的出口数；应用时写回这一格。
    #[cfg(feature = "factory")]
    sorter_at: Option<(BlockPos, usize)>,
    #[cfg(feature = "factory")]
    form_at: Option<covers::FormTarget>,
    #[cfg(feature = "factory")]
    site_at: Option<site::OpenSite>,
    /// 调度节点页对应的节点位置；应用时写回这一格。
    #[cfg(feature = "factory")]
    route_at: Option<BlockPos>,
    /// 单机窗口的预测快照与待提交动作。
    local: window_commit::Local,
    /// 打开界面时产生的告警（例如损坏 `player.json`），交由窗口循环推入 HUD 队列。
    startup_notices: Vec<String>,
}

impl VoxelUi {
    /// 不绑定存档的界面（测试用）。
    #[cfg(test)]
    pub fn new(game: &VoxelGame) -> Result<Self, String> {
        Self::in_world(game)
    }

    /// 读设置和该世界上次的玩家物品；创造背包按体素世界的方块表生成。
    pub fn in_world(game: &VoxelGame) -> Result<Self, String> {
        let (settings, _) = storage::load_settings();
        let mut ui = GameUi::with_catalog(settings, game.shared_catalog());
        let kit = game.bindings().creative_kit(ui.items(), game.registry());
        ui.set_other_inventory(kit);
        let msg = restore::restore_player(&mut ui, game)?;
        if let Some(m) = &msg {
            crate::diag::log(mw_telemetry::Level::Error, "voxel_ui", m);
            eprintln!("{m}");
        }
        let startup_notices = msg.into_iter().collect();
        Ok(Self {
            ui,
            #[cfg(feature = "factory")]
            machine: None,
            #[cfg(feature = "factory")]
            remote_machine: None,
            lock: Default::default(),
            #[cfg(feature = "factory")]
            controller: Default::default(),
            #[cfg(feature = "factory")]
            script: Default::default(),
            casting: None,
            trading: None,
            chest: None,
            furnace: None,
            #[cfg(feature = "vault")]
            terminal: None,
            #[cfg(feature = "vault")]
            online_terminal: Default::default(),
            #[cfg(feature = "vault")]
            drive: None,
            #[cfg(feature = "vault")]
            cabinet: None,
            #[cfg(feature = "vault")]
            cards: None,
            #[cfg(feature = "factory")]
            label_at: None,
            #[cfg(feature = "factory")]
            sorter_at: None,
            #[cfg(feature = "factory")]
            form_at: None,
            #[cfg(feature = "factory")]
            site_at: None,
            #[cfg(feature = "factory")]
            route_at: None,
            local: window_commit::Local::default(),
            refill: Default::default(),
            startup_notices,
        })
    }

    /// 取出初始化期间产生的告警（例如 `player.json` 损坏并已保留原件）。
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.startup_notices)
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
        self.refresh_casting(game);
        self.refresh_trade(game);
        self.snapshot_window(game);
        if let Some(full) = self.run_furnace(game, ctx, &mut raw, extra) {
            return full;
        }
        if let Some(full) = self.run_chest(game, ctx, &mut raw, extra) {
            return full;
        }
        #[cfg(feature = "factory")]
        if let Some(full) = self.run_remote_machine(game, ctx, &mut raw, extra) {
            return full;
        }
        #[cfg(feature = "factory")]
        if let Some(full) = self.run_machine(game, ctx, &mut raw, extra) {
            return full;
        }
        let ui = &mut self.ui;
        let full = ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run(c);
            self.lock.draw(c, game, ui, self.local.online, true);
            #[cfg(feature = "factory")]
            self.controller.draw(c, ui);
            #[cfg(feature = "factory")]
            self.script.draw(c, ui);
            extra(c);
        });
        #[cfg(feature = "factory")]
        self.apply_controller(game);
        #[cfg(feature = "factory")]
        self.apply_script(game);
        full
    }

    /// 取走界面产生的动作。窗口关闭后忘掉目标位置，丢出的物品由调用方扔进世界。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        let actions = self.ui.take_actions();
        if actions.contains(&UiAction::Closed) {
            #[cfg(feature = "factory")]
            {
                self.machine = None;
                self.forget_remote_machine();
            }
            self.lock = Default::default();
            #[cfg(feature = "factory")]
            {
                self.controller = Default::default();
                self.script = Default::default();
            }
            self.casting = None;
            self.trading = None;
            self.chest = None;
            self.furnace = None;
            #[cfg(feature = "vault")]
            {
                self.terminal = None;
                self.drive = None;
                self.cabinet = None;
                self.cards = None;
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests;
