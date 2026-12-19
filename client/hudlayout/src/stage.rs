use crate::place::slide;
use crate::{Layer, Rect, Shift};

/// 一个登记过的元素。
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: &'static str,
    pub layer: Layer,
    pub rect: Rect,
}

/// 一帧的界面舞台：记录每个元素占的位置和层级。每帧新建，不跨帧保存。
#[derive(Clone, Debug)]
pub struct Stage {
    screen: Rect,
    gap: f32,
    entries: Vec<Entry>,
}

impl Stage {
    /// `screen` 是可用区域，`gap` 是元素之间至少留的空隙。
    pub fn new(screen: Rect, gap: f32) -> Self {
        Self {
            screen,
            gap,
            entries: Vec::new(),
        }
    }

    pub fn screen(&self) -> Rect {
        self.screen
    }

    /// 登记一个位置固定的元素，原样记下，不挪动。
    pub fn reserve(&mut self, id: &'static str, layer: Layer, rect: Rect) {
        self.entries.push(Entry { id, layer, rect });
    }

    /// 为一个可挪动的元素找位置：先试 `want`，被同层或更低层已登记的元素挡住时，
    /// 先往 `prefer` 方向挪，放不下再往反方向挪，都不行就留在屏幕内原位。结果会被登记。
    ///
    /// 高于 `layer` 的元素不参与避让：它们本来就盖在上面，由绘制顺序处理。
    /// 面板以上的层（见 [`Layer::blocks_input`]）不避让任何东西。
    pub fn place(&mut self, id: &'static str, layer: Layer, want: Rect, prefer: Shift) -> Rect {
        let rect = self.find(layer, want, prefer);
        self.reserve(id, layer, rect);
        rect
    }

    fn find(&self, layer: Layer, want: Rect, prefer: Shift) -> Rect {
        let want = want.clamped_into(&self.screen);
        if layer.blocks_input() {
            return want;
        }
        let blockers: Vec<Rect> = self
            .entries
            .iter()
            .filter(|e| e.layer <= layer)
            .map(|e| e.rect)
            .collect();
        [prefer, prefer.opposite()]
            .into_iter()
            .find_map(|d| slide(want, d, self.gap, &self.screen, &blockers))
            .unwrap_or(want)
    }

    /// 矩形是否被更高层的元素盖住了一部分。
    pub fn covered(&self, layer: Layer, rect: &Rect) -> bool {
        self.entries
            .iter()
            .any(|e| e.layer > layer && e.rect.overlaps(rect))
    }

    /// 屏幕点 `(x, y)` 上最靠上的元素；同层后登记的在上。
    pub fn topmost_at(&self, x: f32, y: f32) -> Option<&Entry> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.rect.contains(x, y))
            .max_by_key(|(i, e)| (e.layer, *i))
            .map(|(_, e)| e)
    }

    /// 屏幕点是否落在拦截输入的层上；是的话鼠标不该再点到世界和常驻显示。
    pub fn input_blocked_at(&self, x: f32, y: f32) -> bool {
        self.entries
            .iter()
            .any(|e| e.layer.blocks_input() && e.rect.contains(x, y))
    }

    /// 从下到上的绘制顺序：先按层，同层按登记先后。
    pub fn paint_order(&self) -> Vec<&Entry> {
        let mut v: Vec<&Entry> = self.entries.iter().collect();
        v.sort_by_key(|e| e.layer); // 稳定排序，同层保持登记顺序
        v
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}
