//! 指南书规则：页面分类与解锁、全文搜索、浏览历史与书签、立体场景、嵌入组件。
//! 纯逻辑，不依赖窗口与图形；页面正文与数值由调用方从游戏数据读入，这里不手写。

mod history;
mod pages;
mod scene;
mod search;
mod widgets;

pub use history::{History, BOOKMARK_KEY};
pub use pages::{unlinked_machines, GuideUnlocks, PageClass, UNLOCK_KEY};
pub use scene::{rotate_yaw, Note, Scene};
pub use search::{search, Hit, Page};
pub use widgets::{item_card, recipe_card, ItemCard, RecipeCard, WidgetKind};
