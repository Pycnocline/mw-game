use crate::Layer;

/// 一帧里打开着、要接管输入的界面。鼠标和按键只归最上面一层，下面的层和游戏都收不到。
///
/// 和 [`Stage`](crate::Stage) 分开：`Stage` 管位置，`Focus` 管输入归谁；
/// 聊天框打开时它接管输入，但淡出的聊天消息不接管，所以两者不能共用一个判断。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    open: Vec<(Layer, &'static str)>,
}

impl Focus {
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一个打开着、要接管输入的界面。
    pub fn with(mut self, open: bool, layer: Layer, id: &'static str) -> Self {
        if open {
            self.open.push((layer, id));
        }
        self
    }

    /// 输入的归属：最上面的层；同层取后登记的。没有界面打开时为 `None`，输入归游戏。
    pub fn owner(&self) -> Option<(Layer, &'static str)> {
        self.open
            .iter()
            .copied()
            .enumerate()
            .max_by_key(|(i, (l, _))| (*l, *i))
            .map(|(_, e)| e)
    }

    /// 输入是否归 `id`。
    pub fn owned_by(&self, id: &str) -> bool {
        self.owner().is_some_and(|(_, o)| o == id)
    }

    /// 是否有界面接管了输入，游戏不该再响应鼠标和游玩按键。
    pub fn captured(&self) -> bool {
        !self.open.is_empty()
    }
}
