//! 界面能力与范围登记：由宿主按已加载玩法包开关配方查询面板、创造标签页与配方站范围。

use mw_items::{Category, RecipeRegistry};
use std::collections::BTreeSet;
use std::ops::Deref;

/// 按需借用或过滤后的配方表，避免要求 `RecipeRegistry` 实现 `Clone`。
pub(crate) enum ScopedRecipes<'a> {
    Borrowed(&'a RecipeRegistry),
    Owned(Box<RecipeRegistry>),
}

impl Deref for ScopedRecipes<'_> {
    type Target = RecipeRegistry;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Borrowed(r) => r,
            Self::Owned(r) => r,
        }
    }
}

/// 查询栏用的配方表：原表，或缓存下来的过滤表。
pub(crate) enum CachedRecipes<'a> {
    Borrowed(&'a RecipeRegistry),
    Shared(std::rc::Rc<RecipeRegistry>),
}

impl Deref for CachedRecipes<'_> {
    type Target = RecipeRegistry;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Borrowed(r) => r,
            Self::Shared(r) => r,
        }
    }
}

/// 宿主注入给 [`crate::Ui`] 的玩法包界面范围。默认值对应纯基础沙盒。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiScope {
    pub(crate) recipe_panel: bool,
    pub(crate) creative_tabs: Vec<(String, Option<Category>)>,
    pub(crate) stations: Option<BTreeSet<String>>,
}

impl UiScope {
    /// 纯基础沙盒的默认创造标签页（不含“机器”标签页，末项恒为“背包”）。
    pub fn base_tabs() -> Vec<(String, Option<Category>)> {
        vec![
            ("ui.creative.tab.all".into(), None),
            ("ui.creative.tab.block".into(), Some(Category::Block)),
            ("ui.creative.tab.tool".into(), Some(Category::Tool)),
            ("ui.creative.tab.material".into(), Some(Category::Material)),
            ("ui.creative.tab.other".into(), Some(Category::Other)),
            ("ui.creative.tab.bag".into(), None),
        ]
    }

    /// 启用全局配方查询面板（如 `U` 键）。
    pub fn enable_recipes(&mut self) {
        self.recipe_panel = true;
    }

    /// 在“背包”之前登记一个创造分类标签页；同名标签已存在时保持原样。
    pub fn register_creative_tab(
        &mut self,
        index: usize,
        label: impl Into<String>,
        category: Category,
    ) {
        let label = label.into();
        if self.creative_tabs.iter().any(|(name, _)| name == &label) {
            return;
        }
        let bag = self.creative_tabs.len().saturating_sub(1);
        self.creative_tabs
            .insert(index.min(bag), (label, Some(category)));
    }

    /// 追加允许在配方查询面板中展示的配方站名称。
    pub fn register_stations<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        let Some(set) = self.stations.as_mut() else {
            return;
        };
        for name in names {
            set.insert(name.to_owned());
        }
    }

    /// 允许配方查询面板展示全部已登记配方站。
    pub fn allow_all_stations(&mut self) {
        self.stations = None;
    }

    /// 同 [`Self::scoped_recipes`]，过滤出来的表存进 `cache`，下一帧直接用。
    pub(crate) fn cached_recipes<'a>(
        &self,
        recipes: &'a RecipeRegistry,
        cache: &crate::lookup_dock::cache::Cache,
    ) -> CachedRecipes<'a> {
        let Some(allowed) = self.stations.as_ref() else {
            return CachedRecipes::Borrowed(recipes);
        };
        CachedRecipes::Shared(cache.scoped(
            recipes,
            allowed,
            || match self.scoped_recipes(recipes) {
                ScopedRecipes::Owned(r) => *r,
                ScopedRecipes::Borrowed(_) => RecipeRegistry::default(),
            },
        ))
    }

    pub(crate) fn scoped_recipes<'a>(&self, recipes: &'a RecipeRegistry) -> ScopedRecipes<'a> {
        let Some(allowed) = self.stations.as_ref() else {
            return ScopedRecipes::Borrowed(recipes);
        };
        let mut filtered = RecipeRegistry::default();
        for recipe in recipes.all() {
            if allowed.contains(&recipe.station) {
                let _ = filtered.add(recipe.clone());
            }
        }
        ScopedRecipes::Owned(Box::new(filtered))
    }
}

impl Default for UiScope {
    fn default() -> Self {
        Self {
            recipe_panel: false,
            creative_tabs: Self::base_tabs(),
            stations: Some(
                ["hand", "workbench", "furnace"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            ),
        }
    }
}
