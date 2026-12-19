/// 轴对齐矩形，左上角加宽高。
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    /// 两个矩形是否有面积重叠（只贴边不算）。
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
    /// 四周各扩 `m`（负数为收缩）。
    pub fn grow(&self, m: f32) -> Rect {
        Rect::new(self.x - m, self.y - m, self.w + 2. * m, self.h + 2. * m)
    }
    pub fn moved(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    /// 整个落在 `outer` 里。
    pub fn inside(&self, outer: &Rect) -> bool {
        self.x >= outer.x - 1e-3
            && self.y >= outer.y - 1e-3
            && self.right() <= outer.right() + 1e-3
            && self.bottom() <= outer.bottom() + 1e-3
    }
    /// 平移到 `outer` 里；比 `outer` 大时贴左上。
    pub fn clamped_into(&self, outer: &Rect) -> Rect {
        let x = self.x.min(outer.right() - self.w).max(outer.x);
        let y = self.y.min(outer.bottom() - self.h).max(outer.y);
        Rect::new(x, y, self.w, self.h)
    }
}
