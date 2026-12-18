//! 物品界面的桌面外壳：持有界面状态，把 egui 输入喂给它，再把绘制命令画出来。
//!
//! 演示用的快捷栏和方块放置仍由原界面负责。游玩时这里只响应 Esc、E、U，
//! 打开界面后才接管鼠标和其余按键。

use crate::survival::{self, Mode};
use mw_items::{ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_ui::machine::MachineModel;
use mw_ui::{Data, DrawList, Key, Screen, Settings, Ui, UiAction, UiEvent};
use mw_uipaint::{paint, FlatIcons, IconSource, PackIcons, Translator};
use std::{env, path::PathBuf};

/// 材质包目录：`MW_PACK` 优先，否则从当前目录和程序所在目录向上找 `assets/packs/default`。
fn pack_dirs() -> Vec<PathBuf> {
    if let Some(dir) = env::var_os("MW_PACK") {
        return vec![PathBuf::from(dir)];
    }
    let starts = [env::current_dir().ok(), env::current_exe().ok()];
    for start in starts.into_iter().flatten() {
        for dir in start.ancestors() {
            let pack = dir.join("assets/packs/default");
            if pack.join("pack.json").is_file() {
                return vec![pack];
            }
        }
    }
    Vec::new()
}

pub struct GameUi {
    items: ItemRegistry,
    recipes: RecipeRegistry,
    pub ui: Ui,
    pub player: PlayerInv,
    /// 另一个模式的背包，切换模式时互换。
    other: PlayerInv,
    mode: Mode,
    /// 只有在游玩面板里才响应输入。其他面板（订单台、帮助、原菜单）打开时为假。
    pub active: bool,
    actions: Vec<UiAction>,
    translator: Translator,
    icons: Option<Box<dyn IconSource>>,
    points: (f32, f32),
    scale: f32,
    /// 截图用：窗口尺寸确定后自动打开背包并把指针放到这里（界面坐标）。
    demo_hover: Option<(f32, f32)>,
}

impl GameUi {
    pub fn new(settings: Settings) -> Result<Self, String> {
        let (items, recipes) = mw_items::builtin().map_err(|e| e.to_string())?;
        Ok(Self {
            other: survival::creative_kit(&items),
            items,
            recipes,
            translator: Translator::new(settings.gui_scale),
            scale: settings.gui_scale,
            ui: Ui::new((0., 0.), settings),
            player: PlayerInv::new(),
            mode: Mode::Survival,
            active: true,
            actions: Vec::new(),
            icons: None,
            points: (0., 0.),
            demo_hover: None,
        })
    }

    /// 截图用的示例状态：背包里有几样东西，指针抓着一堆木板悬在一格上。
    pub fn demo(&mut self) {
        for (slot, key) in [(0, "strap"), (1, "strap"), (3, "bulk_core")] {
            let id = self.items.id(key).expect("内置物品");
            self.player.upgrades.set(slot, Some(ItemStack::new(id, 1)));
        }
        let pouch = self.items.id("leather_pack").expect("内置物品");
        self.player.back.set(0, Some(ItemStack::new(pouch, 1)));
        self.player.sync(&self.items);
        for (key, n) in [
            ("iron_pick", 1),
            ("torch", 24),
            ("plank", 40),
            ("coal", 17),
            ("iron_ingot", 9),
            ("gear", 3),
            ("copper_ingot", 30),
            ("workbench", 1),
            ("log", 64),
            ("sand", 12),
        ] {
            let id = self.items.id(key).expect("内置物品");
            self.player.give(&self.items, ItemStack::new(id, n));
        }
        let coal = self.items.id("coal").expect("内置物品");
        self.player.pack.set(2, Some(ItemStack::new(coal, 150)));
        self.player.cursor.0 = Some(ItemStack::new(self.items.id("plank").unwrap(), 12));
        self.demo_hover = Some((236., 150.));
    }

    /// 界面是否正在接管鼠标和键盘。
    pub fn open(&self) -> bool {
        self.active && self.ui.wants_pointer()
    }

    pub fn paused(&self) -> bool {
        self.active && self.ui.pauses_game()
    }

    /// 取走本帧积累的、需要游戏处理的动作。
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.actions)
    }

    /// 每帧调用一次：处理本帧输入，再画出当前界面。
    pub fn run(&mut self, ctx: &egui::Context) {
        self.run_with(ctx, None);
    }

    /// 同 [`run`](Self::run)，机器界面打开时用 `machine` 提供格子内容。
    pub fn run_with(&mut self, ctx: &egui::Context, machine: Option<&mut dyn MachineModel>) {
        let mut machine = machine;
        let rect = ctx.screen_rect();
        let points = (rect.width(), rect.height());
        // 窗口太矮放不下最高的面板时，自动把界面缩小一点。
        let scale = (self.ui.settings.gui_scale)
            .min(points.1 / mw_ui::tallest_panel())
            .max(0.5);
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
            if let Some((x, y)) = self.demo_hover.take() {
                self.ui.open_inventory(true);
                self.ui
                    .event(&UiEvent::Move { x, y }, &data, &mut self.player, None);
            }
        }
        let (events, time) = ctx.input(|i| (i.events.clone(), i.time));
        let typing = matches!(self.ui.screen, Screen::Recipes(_) | Screen::Label(_));
        let hud_only = !self.ui.wants_pointer();
        for ev in self.translator.translate(&events, time, typing) {
            // 没有界面打开时，只认 Esc、E、U，其余输入留给游戏。
            if hud_only
                && !matches!(
                    ev,
                    UiEvent::Key(Key::Escape | Key::Inventory | Key::Recipes)
                )
            {
                continue;
            }
            let got = match machine.as_mut() {
                Some(m) => self.ui.event(&ev, &data, &mut self.player, Some(&mut **m)),
                None => self.ui.event(&ev, &data, &mut self.player, None),
            };
            self.actions.extend(got);
        }
        if self.icons.is_none() {
            let (icons, problems) = PackIcons::load(ctx, &pack_dirs(), &self.items);
            problems.iter().for_each(|p| eprintln!("材质包图标：{p}"));
            self.icons = Some(Box::new(icons));
        }
        let icons = self.icons.as_deref().unwrap_or(&FlatIcons);
        let mut list = DrawList::default();
        let shown = machine.as_deref();
        self.ui.draw_screen(&data, &self.player, shown, &mut list);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-ui"));
        paint(
            &ctx.layer_painter(layer),
            &list,
            scale,
            egui::Vec2::ZERO,
            icons,
        );
    }
}

mod mode;
#[cfg(test)]
mod tests;
