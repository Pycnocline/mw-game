//! 以独立列举的顺序核对真实接线、开服清单和恢复后的注册表。纯底座同样跑空选项。
use mw_pack_host::BUILTINS;
use mw_play::{pack_config_from_requirements, resolve_pack_plan, PackConfig};
use mw_runtime::{resolve_packs, PackRequirements, ENGINE_VERSION};

#[test]
fn every_compiled_selection_matches_the_standalone_catalog() {
    let flags = PackConfig::default();
    let available = [
        flags.enable_factory,
        flags.enable_vault,
        flags.enable_farm,
        flags.enable_husbandry,
        flags.enable_combat,
    ];
    for mask in 0u8..32 {
        let enabled = |bit: u8| mask & (1 << bit) != 0;
        if (0..5).any(|bit| enabled(bit) && !available[bit as usize]) {
            continue;
        }
        let config =
            PackConfig::from_flags(enabled(0), enabled(1), enabled(2), enabled(3), enabled(4));
        let result = resolve_pack_plan(&config);
        if enabled(1) && !enabled(0) {
            assert!(result.is_err(), "未启用工厂时不能单独启用库网");
            continue;
        }
        let expected = [
            ("combat", 4),
            ("farm", 2),
            ("fluidfield", 0),
            ("husbandry", 3),
            ("logistics", 0),
            ("machine", 0),
            ("power", 0),
            ("structure", 0),
            ("vault", 1),
        ]
        .into_iter()
        .filter_map(|(id, bit)| enabled(bit).then_some(id))
        .collect::<Vec<_>>();
        let plan = result.unwrap();
        assert_eq!(
            plan.ordered.iter().map(|p| p.id).collect::<Vec<_>>(),
            expected
        );
        let reversed = BUILTINS
            .iter()
            .rev()
            .filter(|m| expected.contains(&m.id))
            .copied()
            .collect::<Vec<_>>();
        let host = resolve_packs(ENGINE_VERSION, &reversed).unwrap();
        // 比较完整的清单，防止服务端描述遗漏域、依赖、命名空间或最低版本。
        assert_eq!(plan, host);
        let req = PackRequirements::from_plan(ENGINE_VERSION, &host);
        let restored = pack_config_from_requirements(&req).unwrap();
        assert_eq!(resolve_pack_plan(&restored).unwrap(), plan);
    }
}

#[test]
fn saved_domain_keys_match_the_gameplay_codecs() {
    let plan = resolve_packs(ENGINE_VERSION, BUILTINS).unwrap();
    assert_eq!(plan.len(), 9);
    #[cfg(feature = "combat")]
    assert_eq!(
        plan.get("combat").unwrap().domains,
        &[mw_play::COMBAT_STATE_DOMAIN]
    );
    #[cfg(feature = "farm")]
    assert_eq!(
        plan.get("farm").unwrap().domains,
        &[mw_play::FARM_PLOTS_DOMAIN]
    );
    #[cfg(feature = "husbandry")]
    assert_eq!(
        plan.get("husbandry").unwrap().domains,
        &[mw_play::HUSBANDRY_PENS_DOMAIN]
    );
}
