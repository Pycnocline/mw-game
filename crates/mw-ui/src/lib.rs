//! 与渲染器无关的游戏界面。输入是 `UiEvent`，输出是 `DrawList` 和 `UiAction`。
//! 后端只需实现 `Painter`，界面不引用窗口、图形库或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod action;
mod creative_ops;
pub mod creative_screen;
mod disposal_screen;
pub mod draw;
pub mod drive_screen;
pub mod frequency;
mod grid_buttons;
pub mod hud;
pub mod i18n;
pub mod input;
mod inventory_layout;
pub mod inventory_screen;
pub mod keybinds;
mod keys_page;
pub mod label_screen;
pub mod list_screen;
pub mod look_card;
pub mod lookup_dock;
pub mod machine;
mod machine_ctx;
pub mod machine_recipe;
pub mod machine_spec;
pub mod machine_valve;
pub mod menu;
pub mod metal;
pub mod notice;
pub mod pack_ui;
pub mod pad_binds_page;
pub mod pad_nav;
pub mod pixel;
pub mod recipe_card;
mod recipe_tree_view;
pub mod recipe_view;
pub mod recipe_window;
pub mod route_screen;
mod scale;
pub mod settings;
mod settings_page;
pub mod site_screen;
mod skin;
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
mod ui_lookup;
mod ui_open;
mod ui_scope;
pub mod vault_screen;
pub mod widgets;

pub use action::UiAction;
pub use draw::{DrawCmd, DrawList, Painter, Rect};
pub use drive_screen::{DriveDisk, DriveScreen};
pub use input::{Button, Key, UiEvent};
pub use inventory_layout::tallest_panel;
pub use keybinds::accessibility::{Accessibility, HoldMode, LatchSlot, LatchState};
pub use keybinds::gamepad::{radial_deadzone, GridFocus, NavDir, PadBinds, PadButton};
pub use keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadFrame, PadState};
pub use keybinds::{function_hint, hud_hint, key_label, Action, KeyBinds};
pub use label_screen::{TagChoice, TagPalette};
pub use list_screen::{ListChoice, ListRow};
pub use look_card::LookCard;
pub use notice::{NoticeQueue, DEFAULT_NOTICE_TTL};
pub use pack_ui::UiScope;
pub use pad_nav::{pad_ui_events, route_pad_frame, PadRoute, StickNav};
pub use route_screen::RouteChoice;
pub use scale::{content_min, effective_scale};
pub use settings::Settings;
pub use site_screen::SiteScreen;
pub use tank_screen::{TankRow, TankScreen};
pub use title::{
    ConnectMode, CrashBanner, PackSelection, Title, TitleAction, WorldEntry, WorldHealthBadge,
    WorldProfileKind,
};
pub use ui::{Data, Screen, Ui};
pub use vault_screen::{VaultPreview, VaultQuery, VaultRow, VaultScreen, VaultSort, VaultTab};
pub use widgets::{draw_focus_ring, nav_grid};
