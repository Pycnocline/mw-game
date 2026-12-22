//! 镜头泡在水里时，渲染器要知道的几件事。由调用方按世界里的方块算好传入。

/// 镜头头顶的那片水。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Submerged {
    /// 正上方水面的高度，世界坐标。
    pub surface: f32,
    /// 镜头所在那一格的天光和方块光，全亮为 1。
    pub sky: f32,
    pub lamp: f32,
}
