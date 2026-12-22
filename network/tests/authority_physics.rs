//! 独立服务端物理注册表装配与双宿主同源对照测试。
use mw_network::authority::pack_physics_registry;
use mw_physics::MaterialId;
use mw_runtime::{resolve_packs, ENGINE_VERSION};

#[test]
fn server_physics_registry_matches_shared_packs_on_empty_plan() {
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let shared = mw_packs::builtin().build_physics_registry(&empty).unwrap();
    let server = pack_physics_registry(&empty).unwrap();
    assert_eq!(server, shared);
    assert_eq!(
        server.block_material("base:ice").map(MaterialId::as_str),
        Some("base:ice")
    );
    assert!(server
        .material(&MaterialId("base:farmland".into()))
        .is_none());
}

#[cfg(feature = "farm")]
#[test]
fn server_farm_physics_keeps_farmland_solid_and_crops_without_fake_support() {
    let reg = mw_packs::builtin();
    let plan = resolve_packs(
        ENGINE_VERSION,
        &[reg.get("farm").expect("farm registered").manifest],
    )
    .unwrap();
    let shared = reg.build_physics_registry(&plan).unwrap();
    let server = pack_physics_registry(&plan).unwrap();
    assert_eq!(server, shared);
    assert_eq!(
        server
            .block_material("base:farmland")
            .map(MaterialId::as_str),
        Some("base:farmland")
    );
    for stage in 1..=4 {
        assert!(
            server
                .block_material(&format!("base:crop_wheat_s{stage}"))
                .is_none(),
            "non-solid crop stage {stage} must not bind a ground support material"
        );
    }

    // 禁用农耕包重开时，缺失材质安全回退到 base:plain。
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let closed = pack_physics_registry(&empty).unwrap();
    assert_eq!(
        closed.material_or_default(&MaterialId("base:farmland".into())),
        closed.material(&MaterialId("base:plain".into())).unwrap()
    );
}
