//! 放置前置条件：玩法包可以挡住某些方块的放置，动作层不认识具体玩法。
//!
//! 宿主在组装动作视图时交给它一个实现；单机与服务端用同一份。创造模式由动作层放行，不问这里。

/// 放置前置条件。
pub trait PlaceGate {
    /// 玩家 `player` 现在不能放置物品 `item`（稳定名称）时返回给玩家看的原因，能放返回 `None`。
    fn blocked(&self, player: u64, item: &str) -> Option<&'static str>;
}

/// 没有任何前置条件。
#[derive(Clone, Copy, Debug, Default)]
pub struct OpenGate;

impl PlaceGate for OpenGate {
    fn blocked(&self, _: u64, _: &str) -> Option<&'static str> {
        None
    }
}

/// 规则来源缺席（玩法包没装配）时不设限。
impl<T: PlaceGate + ?Sized> PlaceGate for Option<&T> {
    fn blocked(&self, player: u64, item: &str) -> Option<&'static str> {
        self.and_then(|gate| gate.blocked(player, item))
    }
}
