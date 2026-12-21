//! 动作的适用场景。

/// 动作在什么时候生效。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scene {
    /// 任何时候。
    Global,
    /// 在世界里走动，没开窗口。
    Play,
    /// 开着背包、机器等窗口。
    Window,
    /// 坐在载具里。
    Vehicle,
    /// 手里拿着某个工具；字符串是工具的 `命名空间:名称`。
    Tool(String),
}

impl Scene {
    /// 两层里的动作绑同一个键时是否互相打架。全局层与所有层重叠，
    /// 其余只与自己重叠：工具层在拿着工具时盖住走动层，不算冲突。
    pub fn clashes(&self, other: &Scene) -> bool {
        *self == Scene::Global || *other == Scene::Global || self == other
    }
}
