//! 放置前置条件的规则来源：站点宿主里的团队研究快照。

use super::FactoryHost;

impl FactoryHost {
    /// 当前的放置规则；站点宿主或对应玩法包没装配时为 `None`，即不设限。
    pub(in crate::authority) fn place_rules(&self) -> Option<&mw_packs::PlaceRules> {
        self.state
            .sites
            .as_ref()?
            .snapshot::<mw_packs::PlaceRules>()
    }
}
