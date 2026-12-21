//! 准星信息框的位置与缩放，只保存在本地。

/// 屏幕坐标按千分数计，0 到 `SCREEN_SPAN`。
pub const SCREEN_SPAN: u32 = 1000;

/// 准星信息框的布局。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookLayout {
    /// 横向位置，千分数。
    pub x: u32,
    /// 纵向位置，千分数。
    pub y: u32,
    /// 缩放，百分数。
    pub scale: u32,
    min_scale: u32,
    max_scale: u32,
}

impl LookLayout {
    /// 新建布局；缩放范围由调用方给定（说明列没有数值），初始为 100% 并夹进范围。
    pub fn new(x: u32, y: u32, min_scale: u32, max_scale: u32) -> Self {
        let (lo, hi) = (min_scale.min(max_scale), min_scale.max(max_scale));
        Self {
            x: x.min(SCREEN_SPAN),
            y: y.min(SCREEN_SPAN),
            scale: 100.clamp(lo, hi),
            min_scale: lo,
            max_scale: hi,
        }
    }

    /// 拖动：位置按增量移动并夹在屏幕内。
    pub fn drag(&mut self, dx: i32, dy: i32) {
        let mv =
            |v: u32, d: i32| (i64::from(v) + i64::from(d)).clamp(0, i64::from(SCREEN_SPAN)) as u32;
        self.x = mv(self.x, dx);
        self.y = mv(self.y, dy);
    }

    /// 调整缩放，夹在允许范围内。
    pub fn set_scale(&mut self, percent: u32) {
        self.scale = percent.clamp(self.min_scale, self.max_scale);
    }

    /// 序列化成一行本地文本 `x,y,scale`。
    pub fn to_line(&self) -> String {
        format!("{},{},{}", self.x, self.y, self.scale)
    }

    /// 读回 `to_line` 的结果；格式不对返回 `None`，数值仍夹进范围。
    pub fn from_line(line: &str, min_scale: u32, max_scale: u32) -> Option<Self> {
        let mut it = line.split(',').map(|p| p.trim().parse::<u32>());
        let (x, y, s) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
        if it.next().is_some() {
            return None;
        }
        let mut l = Self::new(x, y, min_scale, max_scale);
        l.set_scale(s);
        Some(l)
    }
}
