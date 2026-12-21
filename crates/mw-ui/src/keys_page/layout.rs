//! 按键页各部分的矩形。窗口矮时收起键盘图，只留列表。

use super::{board, KeysPage};
use crate::draw::Rect;
use crate::theme::PAD;

const WIDTH: f32 = 620.0;
const HEIGHT: f32 = 440.0;
pub(super) const ROW: f32 = 20.0;
const FOOTER: f32 = 46.0;
/// 底部按钮：恢复默认、导出、导入、返回。
pub(super) const BUTTONS: usize = 4;

pub(super) struct Geometry {
    pub panel: Rect,
    pub search: Rect,
    pub conflicts: Rect,
    pub tabs_y: f32,
    /// 键盘图区域；放不下时为 `None`。
    pub board: Option<(Rect, f32)>,
    pub list: Rect,
    pub visible: usize,
    pub buttons: [Rect; BUTTONS],
}

impl KeysPage {
    pub(super) fn geometry(size: (f32, f32)) -> Geometry {
        let w = WIDTH.min(size.0 - 8.0).max(200.0);
        let h = HEIGHT.min(size.1 - 8.0).max(160.0);
        let panel = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let inner = w - 2.0 * PAD;
        let search = Rect::new(panel.right() - PAD - 150.0, panel.y + 5.0, 150.0, 20.0);
        let conflicts = Rect::new(search.x - 96.0, search.y, 90.0, 20.0);
        let tabs_y = panel.y + 30.0;
        let unit = (inner / board::UNITS_W).floor().min(30.0);
        let key_h = unit.min(22.0);
        let board_h = key_h * board::ROWS as f32;
        let board = (h - 54.0 - board_h - FOOTER >= 4.0 * ROW && unit >= 14.0).then(|| {
            let x = panel.x + ((w - unit * board::UNITS_W) / 2.0).floor();
            (
                Rect::new(x, tabs_y + 24.0, unit * board::UNITS_W, board_h),
                unit,
            )
        });
        let top = board.map_or(tabs_y + 24.0, |(r, _)| r.bottom() + 6.0);
        let visible = ((panel.bottom() - FOOTER - top) / ROW).floor().max(1.0) as usize;
        let list = Rect::new(panel.x + PAD, top, inner, visible as f32 * ROW);
        let bw = (inner - 3.0 * 6.0) / BUTTONS as f32;
        let buttons = std::array::from_fn(|i| {
            Rect::new(
                panel.x + PAD + i as f32 * (bw + 6.0),
                panel.bottom() - 42.0,
                bw,
                22.0,
            )
        });
        Geometry {
            panel,
            search,
            conflicts,
            tabs_y,
            board,
            list,
            visible,
            buttons,
        }
    }

    pub(super) fn tab_rect(g: &Geometry, i: usize) -> Rect {
        Rect::new(g.panel.x + PAD + i as f32 * 58.0, g.tabs_y, 54.0, 20.0)
    }

    /// 列表第 `row` 行（屏幕上的行号）：整行、键位、恢复默认、解绑。
    pub(super) fn row_rects(g: &Geometry, row: usize) -> [Rect; 4] {
        let r = Rect::new(g.list.x, g.list.y + row as f32 * ROW, g.list.w, ROW - 2.0);
        let unbind = Rect::new(r.right() - 18.0, r.y, 18.0, r.h);
        let reset = Rect::new(unbind.x - 36.0, r.y, 34.0, r.h);
        let chip = Rect::new(reset.x - 114.0, r.y, 110.0, r.h);
        [r, chip, reset, unbind]
    }
}
