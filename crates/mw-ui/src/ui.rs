//! 界面总入口：决定当前显示哪一屏，并把事件分发下去。
use crate::action::UiAction;
use crate::creative_screen::CreativeScreen;
use crate::hud;
use crate::input::{Key, UiEvent};
use crate::inventory_screen::InventoryScreen;
use crate::label_screen::LabelScreen;
use crate::list_screen::ListScreen;
use crate::machine::{MachineModel, MachineScreen};
use crate::settings::Settings;
use crate::vault_screen::VaultScreen;
use crate::{draw::DrawList, drive_screen::DriveScreen};
use crate::{menu::Menu, pack_ui::UiScope};
use crate::{recipe_view::RecipeScreen, route_screen::RouteScreen};
use crate::{site_screen::SiteScreen, tank_screen::TankScreen};
use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};

/// 界面读取的只读数据。
#[derive(Clone, Copy)]
pub struct Data<'a> {
    pub items: &'a ItemRegistry,
    pub recipes: &'a RecipeRegistry,
}

pub enum Screen {
    /// 只有快捷栏和准星，鼠标由游戏接管。
    Hud,
    Inventory(Box<InventoryScreen>),
    /// 创造模式的物品栏：分类标签页，“背包”标签里是普通背包。
    Creative(Box<CreativeScreen>),
    Machine(Box<MachineScreen>),
    Recipes(Box<RecipeScreen>),
    Label(Box<LabelScreen>),
    List(Box<ListScreen>),
    Form(Box<crate::form_screen::FormScreen>),
    Route(Box<RouteScreen>),
    Frequency(Box<crate::frequency::FrequencyScreen>),
    Tank(Box<TankScreen>),
    Site(Box<SiteScreen>),
    Disposal(Box<crate::disposal_screen::Screen>),
    Vault(Box<VaultScreen>),
    Drive(Box<DriveScreen>),
    Pattern(Box<crate::pattern_screen::PatternScreen>),
    Providers(Box<crate::provider_screen::ProviderScreen>),
    Order(Box<crate::order_screen::OrderScreen>),
    Menu(Box<Menu>),
    /// 轮盘、交互菜单、动作搜索。
    Quick(Box<crate::quick::QuickScreen>),
}

pub struct Ui {
    pub screen: Screen,
    pub settings: Settings,
    pub(crate) size: (f32, f32),
    /// 创造模式：按 E 打开创造物品栏而不是普通背包。
    creative: bool,
    /// 准星信息卡；只在没有打开界面时画。
    look: Option<crate::look_card::LookCard>,
    pub(crate) audio_devices: Vec<String>,
    pub(crate) audio_notice: Option<String>,
    pub(crate) scope: UiScope,
    /// 刚离开的界面还没被取走的格子操作（关窗时的退回记录）。
    pub(crate) left_ops: Vec<crate::slot_ops::SlotOp>,
    pub(crate) dock: crate::lookup_dock::LookupDock,
    /// 实验版给的实验项，暂停菜单据此显示实验页。
    lab: Vec<crate::menu::LabRow>,
}

impl Ui {
    /// 换上实验项；暂停菜单开着时当场更新。
    pub fn set_lab(&mut self, rows: Vec<crate::menu::LabRow>) {
        if let Screen::Menu(menu) = &mut self.screen {
            menu.lab = rows.clone();
        }
        self.lab = rows;
    }

    /// 换上这一帧的准星信息卡；`None` 表示没有可显示的目标。
    pub fn set_look(&mut self, card: Option<crate::look_card::LookCard>) {
        self.look = card;
    }

    pub fn new(size: (f32, f32), settings: Settings) -> Self {
        Self {
            screen: Screen::Hud,
            settings,
            size,
            creative: false,
            look: None,
            audio_devices: Vec::new(),
            audio_notice: None,
            scope: UiScope::default(),
            left_ops: Vec::new(),
            dock: Default::default(),
            lab: Vec::new(),
        }
    }

    /// 窗口尺寸变化。尺寸为逻辑像素，即窗口像素除以界面缩放。暂停菜单就地重新布局，
    /// 其他界面关闭，避免布局过期。
    /// 手柄改键页是否正在等待手柄按键。
    pub fn listening_pad(&self) -> bool {
        matches!(&self.screen, Screen::Menu(m) if m.listening_pad())
    }

    /// 把手柄按键绑给手柄改键页里正在等待的动作，并同步设置。
    pub fn bind_pad(&mut self, button: crate::keybinds::gamepad::PadButton) -> Vec<UiAction> {
        let Screen::Menu(m) = &mut self.screen else {
            return vec![];
        };
        let actions = m.bind_pad(button);
        self.settings = m.settings.clone();
        actions
    }

    pub fn resize(&mut self, size: (f32, f32)) {
        self.size = size;
        match &mut self.screen {
            Screen::Menu(m) => m.set_size(size),
            screen => *screen = Screen::Hud,
        }
    }

    /// 是否需要释放鼠标给界面使用。
    pub fn wants_pointer(&self) -> bool {
        !matches!(self.screen, Screen::Hud)
    }

    /// 暂停菜单打开时游戏时间应暂停（单人）。
    pub fn pauses_game(&self) -> bool {
        matches!(self.screen, Screen::Menu(_))
    }

    /// 直接关闭当前界面，回到只有快捷栏的状态。
    pub fn close(&mut self) {
        self.dock.window.close();
        self.screen = Screen::Hud;
    }

    /// 创造模式下按 E 打开创造物品栏。
    pub fn set_creative(&mut self, on: bool) {
        self.creative = on;
    }

    pub fn open_creative(&mut self, reg: &ItemRegistry) {
        self.dock.window.close();
        self.screen = Screen::Creative(Box::new(CreativeScreen::with_tabs(
            self.size,
            reg,
            &self.scope.creative_tabs,
        )));
    }

    /// `capacity` 是玩家背包的格数，机器窗口按它排主背包的行数。
    pub fn open_machine(&mut self, machine: &dyn MachineModel, capacity: usize) {
        self.dock.window.close();
        self.screen = Screen::Machine(Box::new(MachineScreen::new(self.size, machine, capacity)));
    }

    /// `machine` 仅在机器界面打开时使用。
    pub(crate) fn screen_event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        let actions = match &mut self.screen {
            Screen::Hud => return self.hud_event(ev, data, player),
            Screen::Inventory(s) => s.event(ev, data, player),
            Screen::Creative(s) => s.event(ev, data, player),
            Screen::Machine(s) => match machine {
                Some(m) => s.event(ev, data, player, m),
                None => vec![UiAction::Closed],
            },
            Screen::Recipes(s) => {
                let scoped = self.scope.scoped_recipes(data.recipes);
                let scoped_data = Data {
                    items: data.items,
                    recipes: &scoped,
                };
                s.event(ev, &scoped_data)
            }
            Screen::Label(s) => s.event(ev),
            Screen::List(s) => s.event(ev),
            Screen::Form(s) => s.event(ev),
            Screen::Route(s) => s.event(ev),
            Screen::Frequency(s) => s.event(ev, data.items, player),
            Screen::Tank(s) => s.event(ev),
            Screen::Site(s) => s.event(ev),
            Screen::Disposal(s) => s.event(ev),
            Screen::Vault(s) => s.event(ev),
            Screen::Drive(s) => s.event(ev),
            Screen::Pattern(s) => s.event(ev, data.items),
            Screen::Providers(s) => s.event(ev),
            Screen::Order(s) => s.event(ev),
            Screen::Menu(s) => s.event(ev),
            Screen::Quick(s) => s.event(ev),
        };
        self.keep_wheel(&actions);
        if let Screen::Menu(m) = &self.screen {
            self.settings = m.settings.clone();
        }
        let leaving = |a: &UiAction| {
            matches!(
                a,
                UiAction::Closed | UiAction::QuitToTitle | UiAction::ExitGame
            )
        };
        if actions.iter().any(leaving) {
            let ops = self.screen_ops();
            self.left_ops.extend(ops);
            self.screen = Screen::Hud;
        }
        actions
    }

    fn hud_event(&mut self, ev: &UiEvent, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Number(n)) if (1..=9).contains(&n) => player.select(n as usize - 1),
            UiEvent::Scroll(d) => player.scroll(d),
            UiEvent::Key(Key::Inventory) if self.creative => self.open_creative(data.items),
            UiEvent::Key(Key::Inventory) => self.open_inventory(false),
            UiEvent::Key(Key::Recipes) if self.scope.recipe_panel => self.open_recipes(data),
            UiEvent::Key(Key::SwapHands) => player.swap_hands(),
            UiEvent::Key(Key::Escape) => {
                let mut menu =
                    Menu::with_recipes(self.size, self.settings.clone(), self.scope.recipe_panel);
                menu.set_audio_devices(self.audio_devices.clone());
                menu.set_audio_notice(self.audio_notice.clone());
                menu.lab = self.lab.clone();
                self.screen = Screen::Menu(Box::new(menu));
            }
            _ => return vec![],
        }
        let opened = self.wants_pointer().then_some(UiAction::Opened);
        opened.into_iter().collect()
    }

    /// 快捷栏、准星和当前界面。
    pub fn draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        hud::draw(data, player, self.size, !self.creative, out);
        self.draw_screen(data, player, machine, out);
    }

    /// 只画打开的界面，不画快捷栏和准星。外壳另有常驻界面时使用。
    pub(crate) fn screen_draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        match &self.screen {
            Screen::Hud => {
                // 外壳自己画快捷栏时也走这里，准星信息卡不能只在 `draw` 里画。
                if let Some(card) = &self.look {
                    crate::look_card::draw(card, data.items, self.size, out);
                }
            }
            Screen::Inventory(s) => s.draw(data, player, out),
            Screen::Creative(s) => s.draw(data, player, out),
            Screen::Machine(s) => {
                if let Some(m) = machine {
                    s.draw(data, player, m, out)
                }
            }
            Screen::Recipes(s) => {
                let scoped = self.scope.scoped_recipes(data.recipes);
                let scoped_data = Data {
                    items: data.items,
                    recipes: &scoped,
                };
                s.draw(&scoped_data, &player.inv, out)
            }
            Screen::Label(s) => s.draw(out),
            Screen::List(s) => s.draw(data.items, out),
            Screen::Form(s) => s.draw(data.items, out),
            Screen::Route(s) => s.draw(data.items, out),
            Screen::Frequency(s) => s.draw(data.items, player, out),
            Screen::Tank(s) => s.draw(out),
            Screen::Site(s) => s.draw(out),
            Screen::Disposal(s) => s.draw(out),
            Screen::Vault(s) => s.draw(data.items, out),
            Screen::Drive(s) => s.draw(data.items, out),
            Screen::Pattern(s) => s.draw(data.items, out),
            Screen::Providers(s) => s.draw(data.items, out),
            Screen::Order(s) => s.draw(data.items, out),
            Screen::Menu(s) => s.draw(out),
            Screen::Quick(s) => s.draw(out),
        }
    }
}
