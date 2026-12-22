//! #2492 物理注册表冻结校验、配对冲突仲裁与双地砖滑行验收测试。
use mw_physics::contact::{normal_load_from_accel, solve_contact, ContactInput};
use mw_physics::{
    MaterialDef, MaterialId, MaterialPairOverride, PhysicsError, PhysicsRegistry,
    PhysicsRegistryBuilder, FIXED_DT, PHYSICS_API_VERSION,
};

fn mat(id: &str) -> MaterialId {
    MaterialId(id.to_owned())
}

fn def(mu_s: f32, mu_k: f32, e: f32) -> MaterialDef {
    MaterialDef {
        static_friction: mu_s,
        kinetic_friction: mu_k,
        restitution: e,
    }
}

fn slide_distance_120hz(reg: &PhysicsRegistry, probe: &MaterialId, block_name: &str) -> f64 {
    let tile_mat = reg.block_material_or_default(block_name);
    let effective = reg.resolve_pair_strict(probe, &tile_mat).unwrap();
    let n_load = normal_load_from_accel(1.0, [0.0, -10.0, 0.0], [0.0, 1.0, 0.0]).unwrap();
    let (mut vx, mut x) = (4.0_f64, 0.0_f64);
    for _ in 0..360 {
        if vx <= 0.0 {
            break;
        }
        let res = solve_contact(&ContactInput {
            contacting: true,
            mass: 1.0,
            dt: FIXED_DT as f32,
            normal_local: [0.0, 1.0, 0.0],
            normal_load: n_load,
            rel_vel_local: [vx as f32, 0.0, 0.0],
            external_tangent_impulse: [0.0; 3],
            material_a: probe.clone(),
            material_b: tile_mat.clone(),
            effective,
        })
        .unwrap();
        vx += f64::from(res.friction_impulse[0]);
        x += vx * FIXED_DT;
    }
    x
}

#[test]
fn registry_rejects_duplicates_unknown_refs_and_invalid_values() {
    let mut b = PhysicsRegistryBuilder::with_defaults();
    assert_eq!(
        b.register_material(mat("base:ice"), def(0.1, 0.1, 0.0), "test")
            .unwrap_err(),
        PhysicsError::DuplicateMaterial("base:ice".into())
    );
    assert!(matches!(
        b.register_material(mat("test:nan"), def(f32::NAN, 0.1, 0.0), "test"),
        Err(PhysicsError::InvalidValue(_))
    ));
    assert!(matches!(
        b.register_material(mat("test:inf"), def(0.2, f32::INFINITY, 0.0), "test"),
        Err(PhysicsError::InvalidValue(_))
    ));
    assert!(matches!(
        b.register_material(mat("test:neg"), def(0.2, -0.1, 0.0), "test"),
        Err(PhysicsError::InvalidValue(_))
    ));
    assert!(matches!(
        b.register_material(mat("test:rest"), def(0.2, 0.1, 1.2), "test"),
        Err(PhysicsError::InvalidValue(_))
    ));

    let mut b_unknown_ov = PhysicsRegistryBuilder::with_defaults();
    b_unknown_ov
        .register_pair_override(MaterialPairOverride {
            pair: (mat("base:plain"), mat("test:missing")),
            effective: def(0.2, 0.2, 0.0),
            source_pack: "test".into(),
        })
        .unwrap();
    assert!(matches!(
        b_unknown_ov.freeze(),
        Err(PhysicsError::UnknownReference(_))
    ));

    let mut b_unknown_blk = PhysicsRegistryBuilder::with_defaults();
    b_unknown_blk
        .register_block_material("test:ghost", mat("test:missing"), "test")
        .unwrap();
    assert!(matches!(
        b_unknown_blk.freeze(),
        Err(PhysicsError::UnknownReference(_))
    ));

    let reg = PhysicsRegistry::with_defaults();
    assert_eq!(reg.api_version(), PHYSICS_API_VERSION);
    assert_eq!(
        reg.material_or_default(&mat("removed:pack_mat")),
        reg.material(&mat("base:plain")).unwrap()
    );
}

#[test]
fn pair_override_arbitration_requires_explicit_manifest_dependency() {
    let setup = |with_dep: bool| {
        let mut b = PhysicsRegistryBuilder::with_defaults();
        b.register_material(mat("mod_a:plate"), def(0.6, 0.5, 0.0), "mod_a")
            .unwrap();
        b.register_material(mat("mod_a:slider"), def(0.6, 0.5, 0.0), "mod_a")
            .unwrap();
        b.register_pair_override(MaterialPairOverride {
            pair: (mat("mod_a:plate"), mat("mod_a:slider")),
            effective: def(0.5, 0.4, 0.0),
            source_pack: "mod_a".into(),
        })
        .unwrap();
        b.register_pair_override(MaterialPairOverride {
            pair: (mat("mod_a:slider"), mat("mod_a:plate")),
            effective: def(0.3, 0.2, 0.0),
            source_pack: "mod_b".into(),
        })
        .unwrap();
        if with_dep {
            b.with_pack_deps("mod_b", ["mod_a".to_owned()]);
        }
        b.freeze()
    };

    assert!(matches!(
        setup(false),
        Err(PhysicsError::ConflictingPairOverride { first, second, .. })
            if first == "mod_a" && second == "mod_b"
    ));

    let reg = setup(true).expect("explicit dep must allow override");
    let eff = reg
        .resolve_pair_strict(&mat("mod_a:plate"), &mat("mod_a:slider"))
        .unwrap();
    assert!((eff.kinetic_friction - 0.2).abs() < 1e-6);
    assert_eq!(reg.override_log().len(), 1);
    assert_eq!(reg.override_log()[0].replaced_pack, "mod_a");
    assert_eq!(reg.override_log()[0].active_pack, "mod_b");
}

#[test]
fn two_registered_floor_tiles_slide_2_and_4_blocks_and_swap_by_data_only() {
    let build = |mu_a: f32, mu_b: f32| {
        let mut b = PhysicsRegistryBuilder::with_defaults();
        b.register_material(mat("test:probe"), def(1.0, 1.0, 0.0), "test")
            .unwrap();
        b.register_material(mat("test:mat_a"), def(mu_a + 0.1, mu_a, 0.0), "test")
            .unwrap();
        b.register_material(mat("test:mat_b"), def(mu_b + 0.1, mu_b, 0.0), "test")
            .unwrap();
        b.register_block_material("test:tile_a", mat("test:mat_a"), "test")
            .unwrap();
        b.register_block_material("test:tile_b", mat("test:mat_b"), "test")
            .unwrap();
        b.register_pair_override(MaterialPairOverride {
            pair: (mat("test:probe"), mat("test:mat_a")),
            effective: def(mu_a + 0.1, mu_a, 0.0),
            source_pack: "test".into(),
        })
        .unwrap();
        b.register_pair_override(MaterialPairOverride {
            pair: (mat("test:probe"), mat("test:mat_b")),
            effective: def(mu_b + 0.1, mu_b, 0.0),
            source_pack: "test".into(),
        })
        .unwrap();
        b.freeze().unwrap()
    };

    let probe = mat("test:probe");
    let reg1 = build(0.4, 0.2);
    let d1_a = slide_distance_120hz(&reg1, &probe, "test:tile_a");
    let d1_b = slide_distance_120hz(&reg1, &probe, "test:tile_b");
    assert!((d1_a - 2.0).abs() <= 0.05, "d1_a={d1_a}");
    assert!((d1_b - 4.0).abs() <= 0.05, "d1_b={d1_b}");

    // 仅交换注册数据，求解器代码完全不变，滑动距离随之互换。
    let reg2 = build(0.2, 0.4);
    let d2_a = slide_distance_120hz(&reg2, &probe, "test:tile_a");
    let d2_b = slide_distance_120hz(&reg2, &probe, "test:tile_b");
    assert!((d2_a - 4.0).abs() <= 0.05, "d2_a={d2_a}");
    assert!((d2_b - 2.0).abs() <= 0.05, "d2_b={d2_b}");
}
