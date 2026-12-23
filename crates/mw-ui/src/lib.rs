//! 与渲染器无关的游戏界面。输入是 `UiEvent`，输出是 `DrawList` 和 `UiAction`。
//! 后端只需实现 `Painter`，界面不引用窗口、图形库或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod action;
pub mod cabinet_screen;
mod casting_screen;
mod creative_ops;
pub mod creative_screen;
mod disposal_screen;
pub mod draw;
pub mod drive_screen;
mod flow_view;
pub mod form_screen;
pub mod frequency;
pub mod hud;
pub mod i18n;
pub mod input;
mod inventory_layout;
pub mod inventory_screen;
pub mod keybinds;
pub mod keys_page;
pub mod label_screen;
pub mod list_screen;
pub mod loading_screen;
pub mod look_card;
pub mod lookup_dock;
pub mod machine;
mod machine_ctx;
pub mod machine_recipe;
pub mod machine_spec;
mod machine_status;
pub mod machine_valve;
pub mod menu;
pub mod metal;
pub mod notice;
mod order_screen;
pub mod pack_ui;
pub mod pad_binds_page;
pub mod pad_nav;
mod pattern_screen;
pub mod perf_screen;
pub mod pixel;
mod provider_screen;
pub mod quick;
pub mod recipe_card;
pub mod recipe_view;
pub mod recipe_window;
pub mod route_screen;
mod scale;
pub mod settings;
mod settings_page;
pub mod site_diagram;
mod site_grid;
pub mod site_screen;
pub mod skin;
mod slot_click;
pub mod slot_ops;
pub mod slot_view;
pub mod slots;
mod tank_screen;
pub mod theme;
pub mod tips;
pub mod title;
pub mod ui;
mod ui_audio;
mod ui_dock;
mod ui_draw;
mod ui_flow;
mod ui_keys;
mod ui_lookup;
mod ui_open;
mod ui_quick;
mod ui_scope;
mod ui_sounds;
pub mod vault_screen;
pub mod widgets;

pub use action::UiAction;
/// 砂床窗口。
pub mod casting {
    pub use crate::casting_screen::{
        flow_seconds, CastCell, CastingCmd, CastingScreen, CastingView, FLOW_SPEED,
    };
}
pub use cabinet_screen::{CabinetData, CabinetPart, CabinetScreen};
pub use draw::{DrawCmd, DrawList, Painter, Rect};
pub use drive_screen::{DriveDisk, DriveScreen};
pub use form_screen::{FormChoice, FormField, FormValue};
pub use input::{Button, Key, UiEvent};
pub use inventory_layout::tallest_panel;
pub use keybinds::accessibility::{Accessibility, HoldMode, LatchSlot, LatchState};
pub use keybinds::gamepad::{radial_deadzone, GridFocus, NavDir, PadBinds, PadButton};
pub use keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadFrame, PadState};
pub use keybinds::{function_hint, hud_hint, key_label, Action, KeyBinds};
pub use keys_page::KeymapRequest;
pub use label_screen::{TagChoice, TagPalette};
pub use list_screen::{ListChoice, ListRow};
pub use look_card::LookCard;
pub use notice::{NoticeQueue, DEFAULT_NOTICE_TTL};
pub use order_screen::{OrderLine, OrderPage, OrderScreen, PlanLine, MAX_ORDER};
pub use pack_ui::UiScope;
pub use pad_nav::{pad_ui_events, route_pad_frame, PadRoute, StickNav};
pub use pattern_screen::{PatternCell, PatternCells, PatternScreen, PatternStatus};
pub use provider_screen::{CardGroup, CardRow, ProviderScreen};
pub use quick::QuickEntry;
pub use route_screen::RouteChoice;
pub use scale::{content_min, effective_scale};
pub use settings::Settings;
pub use site_screen::SiteScreen;
pub use tank_screen::{TankRow, TankScreen};
pub use title::{
    ConnectMode, CrashBanner, PackSelection, Title, TitleAction, TrialGroup, WorldEntry,
    WorldHealthBadge, WorldProfileKind,
};
pub use ui::{Data, Screen, Ui};
pub use ui_audio::UiSound;
pub use ui_quick::interact_entry;
pub use vault_screen::{
    VaultDisks, VaultPreview, VaultQuery, VaultRow, VaultScreen, VaultSort, VaultTab,
};
pub use widgets::{draw_focus_ring, nav_grid};
