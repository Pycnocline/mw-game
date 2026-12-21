//! 体素局的叠加界面：聊天框与命令、HUD 信息、小地图与全屏地图、昼夜时钟、路标。
//!
//! 这里持有全部叠加状态，窗口循环只做三件事：把按键交给 [`Overlay::key`]、每帧调用
//! [`Overlay::update`] 刷新、把 [`Overlay::draw`] 放进界面绘制。命令的执行在 `exec`。

use mw_chat::Chat;
use mw_map::{MapCache, Waypoints};
use mw_ui::i18n::tr_args;
use std::cell::RefCell;
use std::path::PathBuf;

mod chat_draw;
mod clock;
mod death;
mod dimension;
mod exec;
mod exec_diet;
mod exec_dim;
mod exec_env;
mod home;
mod hud;
mod keys;
mod map_draw;
mod map_full;
mod map_source;
mod net_draw;
mod persist;
mod probe_panel;
mod say;
mod stage;
mod status_draw;
mod vitals_draw;
mod web_console;

pub use clock::DayClock;
pub use hud::HudInfo;
pub use keys::Press;
pub use net_draw::{NetAction, NetBadgeKind, NetHudState};

/// 小地图的像素边长（显示时放大两倍）。
pub(crate) const MINI_PX: u32 = 96;

pub struct Overlay {
    pub chat: Chat,
    pub clock: DayClock,
    pub waypoints: Waypoints,
    waypoints_ready: bool,
    /// 本机网页控制台，设置了 `MW_WEB_CONSOLE_PORT` 才有。
    web: Option<web_console::WebConsole>,
    /// F1 隐藏全部 HUD。
    pub shown: bool,
    /// F3 调试信息。
    pub debug: bool,
    /// F6 开发者探针面板。
    pub probe_panel: bool,
    /// 命令想放进系统剪贴板的文字，由窗口循环取走。
    pub clipboard: Option<String>,
    /// F5 视角。
    pub view: mw_player::ViewMode,
    /// F3+G 区块边界、F3+B 碰撞盒。
    pub show_chunks: bool,
    pub show_hitbox: bool,
    /// F3+F6：F3 面板精简（只留帧率与坐标）。
    pub debug_brief: bool,
    /// F3 是否按着，以及按着期间有没有用过组合键（用过就不再在松开时开关面板）。
    f3_down: bool,
    f3_combo: bool,
    pub minimap: bool,
    /// 作弊开关：打开后生存模式也能用 /give、/clear 和飞行。
    pub cheats: bool,
    pub map: map_draw::MapState,
    cache: MapCache,
    /// 地图缓存与路标当前对应的维度（`FileSlug`），随活动维度切换，见 `dimension`。
    dim: String,
    /// 切走的维度的路标与是否已就绪，切回来时取回。
    parked_points: std::collections::HashMap<String, (Waypoints, bool)>,
    gfx: RefCell<map_draw::Gfx>,
    world: Option<PathBuf>,
    /// 当前时刻，秒，用来给聊天行打时间戳。
    now: f64,
    /// 刚刚用按键关掉了聊天或地图：本帧的按键不要再交给物品界面（否则 Esc 会顺手打开菜单）。
    swallow: bool,
    /// 死着时画面上写的死因；活着为空。
    pub death_cause: Option<String>,
    /// 按住 Tab 显示联机在线玩家列表。
    pub show_players: bool,
    /// 远程联机模式下的连接状态与玩家列表；单人模式为 `None`。
    pub net: Option<NetHudState>,
    net_action: RefCell<Option<NetAction>>,
    /// 音效：每帧由窗口循环喂游戏状态。
    pub sfx: crate::sfx::Sfx,
}

impl Overlay {
    pub fn new(world: Option<PathBuf>) -> Self {
        let main_slug = mw_play::main_dimension_slug();
        let mut out = Self {
            chat: Chat::default(),
            clock: DayClock::default(),
            waypoints: Waypoints::default(),
            waypoints_ready: false,
            web: web_console::WebConsole::from_env(world.clone()),
            shown: true,
            debug: false,
            probe_panel: false,
            clipboard: None,
            view: mw_player::ViewMode::First,
            show_chunks: false,
            show_hitbox: false,
            debug_brief: false,
            f3_down: false,
            f3_combo: false,
            minimap: true,
            cheats: persist::load_cheats(world.as_deref()),
            map: map_draw::MapState::default(),
            cache: persist::load_map(world.as_deref(), &main_slug),
            gfx: RefCell::default(),
            dim: main_slug,
            parked_points: Default::default(),
            world,
            now: 0.,
            swallow: false,
            death_cause: None,
            show_players: false,
            net: None,
            net_action: RefCell::new(None),
            sfx: crate::sfx::Sfx::default(),
        };
        #[cfg(not(feature = "claims"))]
        match home::read_waypoints(out.world.as_deref()) {
            Ok((points, _)) => {
                out.waypoints = points;
                out.waypoints_ready = true;
            }
            Err(e) => out.say_fail(tr_args(
                "desk.overlay.waypoints_failed",
                &[("err", &e.to_string())],
            )),
        }
        #[cfg(feature = "claims")]
        if out.world.is_none() {
            out.waypoints_ready = true;
        }
        out
    }

    /// 复用当前游戏会话唯一持锁的存档存储加载路标与个人家，避免并发另开 `DirStore`。
    pub fn load_home(&mut self, game: &mut mw_play::VoxelGame) {
        if self.world.is_none() {
            return;
        }
        match home::load_with_game(self.world.as_deref(), game) {
            Ok(points) => {
                self.waypoints = points;
                self.waypoints_ready = true;
            }
            Err(e) => self.say_fail(tr_args(
                "desk.overlay.waypoints_failed",
                &[("err", &e.to_string())],
            )),
        }
    }

    /// 聊天框、全屏地图或联机断线弹窗打开着：鼠标要释放，按键归它们。
    pub fn captures(&self) -> bool {
        self.chat.is_open() || self.map.open || self.net.as_ref().is_some_and(|n| n.show_modal)
    }

    /// 输入归属：聊天、全屏地图、联机弹窗和物品界面（`panel_open`）里最上面的一层。
    pub fn focus(&self, panel_open: bool) -> mw_hudlayout::Focus {
        use mw_hudlayout::Layer;
        let modal = self.net.as_ref().is_some_and(|n| n.show_modal);
        mw_hudlayout::Focus::new()
            .with(self.chat.is_open(), Layer::Chat, "chat")
            .with(self.map.open, Layer::Panel, "map")
            .with(panel_open, Layer::Panel, "ui")
            .with(modal, Layer::Modal, "net")
    }

    /// 本帧是否该把按键挡在物品界面之外；读一次就清掉。
    pub fn take_swallow(&mut self) -> bool {
        std::mem::take(&mut self.swallow) || self.captures()
    }

    pub fn save(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if let Some(e) = self.save_waypoints() {
            errs.push(e);
        }
        if let Some(e) = persist::save_map(self.world.as_deref(), &self.dim, &self.cache) {
            errs.push(e);
        }
        errs
    }

    /// 路标改动只存路标，不重写整张地图。
    pub(crate) fn save_waypoints(&self) -> Option<String> {
        if self.waypoints_ready {
            persist::save(self.world.as_deref(), &self.dim, &self.waypoints)
        } else {
            None
        }
    }

    /// 体征与饮食随开档的玩家记录还原；保存由宿主统一暂存，见 `VoxelUi::stage`。
    pub fn load_vitals(&self, game: &mut mw_play::VoxelGame) {
        persist::load_vitals(game);
    }

    /// 接上声卡和资源包里的音效。开一局时调用一次；测试不调用，保持无声。
    pub fn start_audio(&mut self, pack: Option<PathBuf>) {
        self.start_audio_with_device(pack, None);
    }

    /// 接上指定输出设备的声卡和资源包里的音效（`None` 表示默认设备）。
    pub fn start_audio_with_device(&mut self, pack: Option<PathBuf>, device: Option<&str>) {
        self.sfx = crate::sfx::Sfx::open_with_device(pack, device);
    }

    pub(crate) fn set_cheats(&mut self, on: bool) {
        self.cheats = on;
        persist::save_cheats(self.world.as_deref(), on);
    }

    /// 当前是否允许作弊类命令和飞行：创造模式，或作弊开关打开。
    pub fn may_cheat(&self, creative: bool) -> bool {
        creative || self.cheats
    }

    /// 每帧一次：按当前权限同步飞行许可和聊天补全范围。
    pub fn sync_permissions(&mut self, game: &mut mw_play::VoxelGame, creative: bool) {
        let ok = self.may_cheat(creative);
        game.allow_flight(ok);
        self.chat.restrict_privileged = !ok;
    }

    /// 每帧一次，需要可写的游戏：执行网页排进来的订单。
    pub fn run_web_orders(&mut self, game: &mut mw_play::VoxelGame) {
        if let Some(web) = &self.web {
            web.run_orders(game);
        }
    }

    /// 每帧一次：同步环境时钟，刷新地图缓存。帧率由窗口按实际展示间隔提供。
    pub fn update(&mut self, game: &mw_play::VoxelGame, _dt: f32, now: f64, _paused: bool) {
        self.now = now;
        self.follow_dimension(game);
        self.clock.sync_from_environment(&game.environment_view());
        self.clock.freeze(game.time_frozen());
        if let Some(web) = &mut self.web {
            web.tick(game, &self.waypoints);
        }
        if self.minimap || self.map.open {
            let p = game.player().body.pos;
            let src = map_source::WorldColumns(game);
            let at = (p.x.floor() as i32, p.z.floor() as i32);
            let changed = self.cache.scan(&src, at, p.y.floor() as i32, 80, 1600);
            if changed > 0 {
                self.gfx.borrow_mut().mark_dirty();
            }
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cmds;
#[cfg(test)]
mod tests_g3;
#[cfg(test)]
mod tests_life;
#[cfg(test)]
mod tests_rect;
#[cfg(test)]
mod tests_view;
