//! `Ui` 上和玩法包范围（配方面板、创造标签页、配方站）有关的登记入口。

use crate::ui::Ui;

impl Ui {
    /// 启用全局配方查询面板（例如 `U` 键）。
    pub fn enable_recipes(&mut self) {
        self.scope.enable_recipes();
    }

    /// 当前是否启用了全局配方查询面板。
    pub fn recipes_enabled(&self) -> bool {
        self.scope.recipe_panel
    }

    /// 在“背包”标签之前登记创造分类标签页。
    pub fn register_creative_tab(
        &mut self,
        index: usize,
        label: impl Into<String>,
        category: mw_items::Category,
    ) {
        self.scope.register_creative_tab(index, label, category);
    }

    /// 追加允许在配方查询面板里展示的配方站。
    pub fn register_stations<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        self.scope.register_stations(names);
    }

    /// 允许配方查询面板展示全部已登记配方站。
    pub fn allow_all_stations(&mut self) {
        self.scope.allow_all_stations();
    }
}
