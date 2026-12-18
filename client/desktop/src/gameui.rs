//! 物品界面的桌面外壳：持有界面状态，把 egui 输入喂给它，再把绘制命令画出来。

use mw_items::{ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_ui::{Data, DrawList, Screen, Settings, Ui, UiAction, UiEvent};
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
    translator: Translator,
    icons: Option<Box<dyn IconSource>>,
    size: (f32, f32),
    /// 截图用：窗口尺寸确定后自动打开背包并把指针放到这里（界面坐标）。
    demo_hover: Option<(f32, f32)>,
}

impl GameUi {
    pub fn new(settings: Settings) -> Result<Self, String> {
        let (items, recipes) = mw_items::builtin().map_err(|e| e.to_string())?;
        Ok(Self {
            items,
            recipes,
            translator: Translator::new(settings.gui_scale),
            ui: Ui::new((0., 0.), settings),
            player: PlayerInv::new(),
            icons: None,
            size: (0., 0.),
            demo_hover: None,
        })
    }

    /// 截图用的示例状态：背包里有几样东西，指针抓着一堆木板悬在一格上。
    pub fn demo(&mut self) {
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
        self.player.cursor.0 = Some(ItemStack::new(self.items.id("plank").unwrap(), 12));
        self.demo_hover = Some((236., 150.));
    }

    /// 每帧调用一次：处理本帧输入，再画出当前界面。返回需要游戏处理的动作。
    pub fn run(&mut self, ctx: &egui::Context) -> Vec<UiAction> {
        let scale = self.ui.settings.gui_scale;
        let rect = ctx.screen_rect();
        let size = (rect.width() / scale, rect.height() / scale);
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        if size != self.size {
            self.size = size;
            self.translator.set_scale(scale);
            self.ui.resize(size);
            if let Some((x, y)) = self.demo_hover {
                self.ui.open_inventory(true);
                self.ui
                    .event(&UiEvent::Move { x, y }, &data, &mut self.player, None);
            }
        }
        let (events, time) = ctx.input(|i| (i.events.clone(), i.time));
        let typing = matches!(self.ui.screen, Screen::Recipes(_));
        let mut actions = Vec::new();
        for ev in self.translator.translate(&events, time, typing) {
            actions.extend(self.ui.event(&ev, &data, &mut self.player, None));
        }
        if self.icons.is_none() {
            let (icons, problems) = PackIcons::load(ctx, &pack_dirs(), &self.items);
            problems.iter().for_each(|p| eprintln!("材质包图标：{p}"));
            self.icons = Some(Box::new(icons));
        }
        let icons = self.icons.as_deref().unwrap_or(&FlatIcons);
        let mut list = DrawList::default();
        self.ui.draw(&data, &self.player, None, &mut list);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-ui"));
        paint(
            &ctx.layer_painter(layer),
            &list,
            scale,
            egui::Vec2::ZERO,
            icons,
        );
        actions
    }
}
