//! 相邻站点之间的供料接口：一边报“缺什么”，一边报“有多少”，宿主负责搬。
//!
//! 站点之间互相看不见。宿主对每个 [`Needs`] 的站点查它六个邻格里 [`Supplies`] 的站点，
//! 先向供方发 `drain 种类 数量`，再向需方发 `fill 种类 数量`；两边各认这一条命令即可。

/// 缺料的站点视图。
pub trait Needs {
    /// 现在缺哪一种、缺多少；不缺为 `None`。
    fn need(&self) -> Option<(String, u32)>;
}

/// 能供料的站点视图。
pub trait Supplies {
    /// 某一种现在能给出多少。
    fn supply(&self, kind: &str) -> u32;
}
