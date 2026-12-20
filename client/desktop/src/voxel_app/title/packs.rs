//! 按桌面宿主编译能力提供建档选项。存档恢复则按已保存的清单执行。

use mw_ui::PackSelection;

pub(super) const AVAILABLE: PackSelection = PackSelection {
    factory: cfg!(feature = "factory"),
    vault: cfg!(feature = "vault"),
    farm: cfg!(feature = "farm"),
    husbandry: cfg!(feature = "husbandry"),
    combat: cfg!(feature = "combat"),
};

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::{Key, Settings, Title, TitleAction, UiEvent};

    #[test]
    fn default_creation_only_requests_features_the_desktop_supports() {
        let mut title =
            Title::new((520., 340.), Settings::default(), false).with_available_packs(AVAILABLE);
        title.event(&UiEvent::Key(Key::Enter));
        let actions = title.event(&UiEvent::Key(Key::Enter));
        let [TitleAction::CreateWorld { packs, .. }] = &actions[..] else {
            panic!("expected CreateWorld");
        };
        assert_eq!(packs.factory, cfg!(feature = "factory"));
        assert_eq!(packs.vault, cfg!(feature = "vault"));
        assert_eq!(packs.farm, cfg!(feature = "farm"));
        assert_eq!(packs.husbandry, cfg!(feature = "husbandry"));
        assert_eq!(packs.combat, cfg!(feature = "combat"));
    }
}
