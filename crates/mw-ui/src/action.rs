use mw_items::ItemStack;

use crate::settings::Settings;

/// 界面交给游戏处理的结果。界面本身不碰世界。
#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    /// 把物品丢到玩家面前。
    Drop(ItemStack),
    /// 界面已关闭，客户端应重新接管鼠标。
    Closed,
    /// 有界面打开，客户端应释放鼠标。
    Opened,
    SettingsChanged(Settings),
    SaveGame,
    QuitToTitle,
    ExitGame,
}
