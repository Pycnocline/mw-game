//! 物品界面的桌面外壳：持有界面状态，把 egui 输入喂给它，再把绘制命令画出来。
//!
//! 演示用的快捷栏和方块放置仍由原界面负责。游玩时这里只响应 Esc、E、U，
//! 打开界面后才接管鼠标和其余按键。

use crate::survival::{self, Mode};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_play::PlayerHost;
use mw_ui::machine::MachineModel;
use mw_ui::{Data, DrawList, Key, Screen, Settings, Ui, UiAction, UiEvent};
use mw_uipaint::{FlatIcons, IconSource, PackIcons, PaintCache, Translator};
use std::sync::Arc;

pub struct GameUi {
    items: Arc<ItemRegistry>,
    recipes: Arc<RecipeRegistry>,
    pub ui: Ui,
    /// 模式与两套背包归宿主（见 `mw_play::PlayerHost`），界面只借用当前背包。
    host: PlayerHost,
    /// 只有在游玩面板里才响应输入。其他面板（订单台、帮助、原菜单）打开时为假。
    pub active: bool,
    /// 画快捷栏和准星。
    pub hud: bool,
    actions: Vec<UiAction>,
    sounds: Vec<mw_ui::UiSound>,
    extra_events: Vec<UiEvent>,
    translator: Translator,
    icons: Option<PackIcons>,
    /// 绘制命令没变时沿用上一帧的图形；命令列表的内存也来回复用。
    painted: PaintCache,
    list: DrawList,
    points: (f32, f32),
    scale: f32,
}

/// 窗口大小未知时先用的缩放；第一帧会按窗口重新算。
pub(crate) fn start_scale(setting: f32) -> f32 {
    if setting > 0.0 {
        setting
    } else {
        2.0
    }
}

impl GameUi {
    #[cfg(test)]
    pub fn new(settings: Settings) -> Result<Self, String> {
        let (items, recipes) = mw_play::default_items().map_err(|e| e.to_string())?;
        Ok(Self::with_catalog(
            settings,
            (Arc::new(items), Arc::new(recipes)),
        ))
    }

    pub fn with_catalog(
        settings: Settings,
        (items, recipes): (Arc<ItemRegistry>, Arc<RecipeRegistry>),
    ) -> Self {
        let mut ui = Ui::new((0., 0.), settings.clone());
        ui.enable_recipes();
        ui.register_creative_tab(2, "ui.creative.tab.device", mw_items::Category::Device);
        #[cfg(feature = "factory")]
        ui.allow_all_stations();
        #[cfg(feature = "factory")]
        match mw_play::station_book() {
            Ok(book) => ui.set_station_book(book),
            Err(e) => eprintln!("配方查询缺少机器资料：{e}"),
        }
        Self {
            host: PlayerHost::new(items.clone(), survival::creative_kit(&items)),
            items,
            recipes,
            translator: Translator::new(start_scale(settings.gui_scale)),
            scale: start_scale(settings.gui_scale),
            ui,
            active: true,
            hud: true,
            actions: Vec::new(),
            sounds: Vec::new(),
            extra_events: Vec::new(),
            icons: None,
            painted: PaintCache::default(),
            list: DrawList::default(),
            points: (0., 0.),
        }
    }

    /// 界面是否正在接管鼠标和键盘。
    pub fn open(&self) -> bool {
        self.active && self.ui.wants_pointer()
    }

    /// 界面缩放（窗口太矮时会比设置里的小）。
    /// 当前界面带搜索框或输入框：字母键作文字输入，窗口层要打开输入法。
    pub fn typing(&self) -> bool {
        match &self.ui.screen {
            Screen::Recipes(_) | Screen::Label(_) | Screen::Vault(_) => true,
            // 宿主画的窗口里是文本框。
            Screen::External => true,
            // 编码终端的搜索框和下单窗口的数量框。
            Screen::Pattern(_) | Screen::Order(_) => true,
            Screen::Creative(c) => c.typing() || self.ui.dock_typing(),
            Screen::Route(r) => r.typing(),
            Screen::Menu(_) => self.ui.keys_typing(),
            Screen::Quick(q) => q.typing(),
            _ => self.ui.dock_typing(),
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// 快捷栏在屏幕上的矩形，单位是 egui 点；窗口大小还没定下来时为 `None`。
    pub fn hotbar_bounds(&self) -> Option<egui::Rect> {
        let (w, h) = self.points;
        if w <= 0. || h <= 0. {
            return None;
        }
        let rects = mw_ui::hud::hotbar_rects((w / self.scale, h / self.scale));
        let (a, b) = (rects.first()?, rects.last()?);
        let k = self.scale;
        Some(egui::Rect::from_min_max(
            egui::pos2(a.x * k, a.y * k),
            egui::pos2((b.x + b.w) * k, (a.y + a.h) * k),
        ))
    }

    pub fn paused(&self) -> bool {
        self.active && self.ui.pauses_game()
    }

    /// 轮盘键松开：轮盘开着时执行指着的那一格。
    pub fn release_wheel(&mut self) {
        let got = self.ui.release_wheel();
        self.actions.extend(got);
    }

    /// 打开某个物品的配方页。
    pub fn open_recipes_for(&mut self, item: mw_items::ItemId, uses: bool) {
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        self.ui.open_recipes_for(&data, item, uses);
        self.actions.push(UiAction::Opened);
    }

    /// 取走本帧积累的、需要游戏处理的动作。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.actions)
    }

    /// 压入一批来自宿主 `egui` 面板的界面语义音效事件。
    pub fn push_sounds(&mut self, sounds: impl IntoIterator<Item = mw_ui::UiSound>) {
        self.sounds.extend(sounds);
    }

    /// 取走并清空本帧积累的界面语义音效事件（含 `mw-ui` 与宿主 `egui` 面板）。
    pub fn take_sounds(&mut self) -> Vec<mw_ui::UiSound> {
        let mut out = std::mem::take(&mut self.sounds);
        out.extend(self.ui.take_sounds());
        out
    }

    /// 注入来自非键盘鼠标设备（如手柄）的界面导航事件，在下一帧 `run_with` 中一并分发。
    pub fn push_events(&mut self, events: impl IntoIterator<Item = UiEvent>) {
        self.extra_events.extend(events);
    }

    /// 每帧调用一次：处理本帧输入，再画出当前界面。
    pub fn run(&mut self, ctx: &egui::Context) {
        self.run_with(ctx, None);
    }

    /// 同 [`run`](Self::run)，机器界面打开时用 `machine` 提供格子内容。
    pub fn run_with(&mut self, ctx: &egui::Context, machine: Option<&mut dyn MachineModel>) {
        let mut machine = machine;
        let rect = ctx.content_rect();
        let points = (rect.width(), rect.height());
        // 自动档取放得下的最大整数倍；手动值放不下时降档。
        let scale = mw_ui::effective_scale(self.ui.settings.gui_scale, points);
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        if !self.active {
            // 别的面板接管后，关掉还开着的界面。
            self.ui.close();
            return;
        }
        if points != self.points || scale != self.scale {
            (self.points, self.scale) = (points, scale);
            self.translator.set_scale(scale);
            self.ui.resize((points.0 / scale, points.1 / scale));
        }
        let (events, time) = ctx.input(|i| (i.events.clone(), i.time));
        self.ui.set_creative(self.host.mode() == Mode::Creative);
        let typing = self.typing();
        let binds = &self.ui.settings.keys;
        let recipe_key = if self.ui.recipes_enabled() {
            binds.key(mw_ui::Action::Recipes)
        } else {
            ""
        };
        self.translator.keys = mw_uipaint::KeyMap::from_names(
            binds.key(mw_ui::Action::Inventory),
            recipe_key,
            binds.key(mw_ui::Action::SwapHands),
        );
        let hud_only = !self.ui.wants_pointer();
        let extra = std::mem::take(&mut self.extra_events);
        for ev in self
            .translator
            .translate(&events, time, typing)
            .into_iter()
            .chain(extra)
        {
            // 没有界面打开时，只认 Esc、E、U、F，其余输入留给游戏。
            if hud_only
                && !matches!(
                    ev,
                    UiEvent::Key(Key::Escape | Key::Inventory | Key::Recipes | Key::SwapHands)
                )
            {
                continue;
            }
            let got = match machine.as_mut() {
                Some(m) => self
                    .ui
                    .event(&ev, &data, self.host.inv_mut(), Some(&mut **m)),
                None => self.ui.event(&ev, &data, self.host.inv_mut(), None),
            };
            self.actions.extend(got);
        }
        if self.icons.is_none() {
            let mut icons = PackIcons::load(ctx, &crate::voxel_pack::stack_dirs(), &self.items);
            match crate::block_icons::BlockIcons::load() {
                // 画图用的整套方块贴图随图标来源留到退出世界（默认包约 6 MB，叠高清包约 28 MB）。
                Ok(blocks) => icons.fill(move |name| {
                    let icon = blocks.draw(&format!("base:{name}"))?;
                    Some((icon.width as usize, icon.px))
                }),
                Err(e) => eprintln!("方块图标：{e}"),
            }
            self.icons = Some(icons);
        }
        let icons: &dyn IconSource = match &self.icons {
            Some(icons) => {
                for problem in icons.take_problems() {
                    eprintln!("材质包图标：{problem}");
                }
                icons
            }
            None => &FlatIcons,
        };
        self.sounds.extend(self.ui.take_sounds());
        self.list.cmds.clear();
        let shown = machine.as_deref();
        self.ui
            .draw_screen(&data, self.host.inv(), shown, &mut self.list);
        if self.hud && matches!(self.ui.screen, Screen::Hud) {
            let size = (points.0 / scale, points.1 / scale);
            let survival = self.host.mode() != Mode::Creative;
            mw_ui::hud::draw(&data, self.host.inv(), size, survival, &mut self.list);
        }
        crate::agent::set_ui_snapshot(&self.list, scale);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-ui"));
        self.painted.paint(
            &ctx.layer_painter(layer),
            &mut self.list,
            scale,
            egui::Vec2::ZERO,
            icons,
        );
    }
}

mod cmds;
mod mode;
#[cfg(test)]
mod tests;
