//! 界面层叠与遮挡框架：给屏幕上所有界面元素定统一的层级，并在摆放时避开彼此。
//!
//! 本包不依赖任何其他包，也不认识 egui。调用方每帧新建一个 [`Stage`]，按自己的顺序
//! 登记元素（[`Stage::reserve`]）或请求一个不被遮挡的位置（[`Stage::place`]），
//! 然后用 [`Stage::paint_order`] 决定绘制先后、用 [`Stage::topmost_at`] 决定鼠标点到谁。
//!
//! 输入归属见 [`Focus`]：打开着的界面里最上面的一层接管鼠标和按键。
//!
//! 约定：
//! - 层级见 [`Layer`]，数值大的盖住数值小的；同层按登记先后，后登记的在上。
//! - `place` 只会把请求的矩形挪开，不会挪动已登记的元素，所以固定位置的元素（快捷栏）先登记，
//!   可挪动的元素（状态行、提示）后请求。
//! - 单位由调用方定，只要同一个 `Stage` 里一致即可。

mod focus;
mod place;
mod rect;
mod stage;

pub use focus::Focus;
pub use place::Shift;
pub use rect::Rect;
pub use stage::{Entry, Stage};

/// 界面层级，从下到上。数值越大越靠上，遮挡数值小的层，也先接到鼠标。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// 贴在世界上的标记（准星、方块高亮的文字）。
    World = 0,
    /// 常驻平视显示：快捷栏、生命条、小地图。
    Hud = 1,
    /// 状态行、帧率、调试信息。
    Info = 2,
    /// 聊天窗口。
    Chat = 3,
    /// 背包、机器、地图等面板，打开时挡住下面的操作。
    Panel = 4,
    /// 暂停、死亡、确认框，挡住一切。
    Modal = 5,
    /// 短暂的提示，永远不被遮挡。
    Toast = 6,
}

impl Layer {
    /// 这一层是否把鼠标和键盘从下面的层拦下（面板和弹窗拦，常驻显示和提示不拦）。
    pub fn blocks_input(self) -> bool {
        matches!(self, Layer::Panel | Layer::Modal)
    }
}
