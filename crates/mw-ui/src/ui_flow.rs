//! `Ui` 上打开生产流程图的入口。

use std::rc::Rc;

use mw_items::flow::{FlowBook, Res};

use crate::flow_view::FlowView;
use crate::recipe_window::Target;
use crate::ui::{Data, Ui};

impl Ui {
    /// 打开做出 `target` 的流程图，叠在当前界面上。`data` 的配方表应已按范围过滤。
    pub fn open_flow(&mut self, data: &Data, target: &Res) {
        let book = FlowBook::new(data.items, data.recipes, self.dock.book.fluids());
        self.flow = FlowView::new(Rc::new(book), target, self.size).map(Box::new);
        self.dock.focus = false;
    }

    /// 流程图是否开着。
    pub fn flow_open(&self) -> bool {
        self.flow.is_some()
    }

    /// 配方窗口正在查的东西的流程图；查的是全部流体时什么也不做。
    pub(crate) fn open_flow_from_window(&mut self, data: &Data) {
        let res = match self.dock.window.target() {
            Some(Target::Item { item, .. }) => Res::Item(*item),
            Some(Target::Fluid { key, .. }) => Res::Fluid(key.clone()),
            _ => return,
        };
        self.open_flow(data, &res);
    }
}
