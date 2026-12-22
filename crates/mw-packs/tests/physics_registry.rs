//! `mw-packs` 物理材质声明汇总、冲突仲裁与农耕方块实心/非实心对照测试。
use mw_packs::{PackContent, PackEntry, PackPhysics, PackRegistry};
use mw_physics::{MaterialDef, MaterialId, MaterialPairOverride, PhysicsError};
use mw_runtime::{resolve_packs, PackDep, PackManifest, ENGINE_VERSION};

const fn manifest(id: &'static str, deps: &'static [PackDep]) -> PackManifest {
    PackManifest {
        id,
        version: ENGINE_VERSION,
        engine_min: ENGINE_VERSION,
        deps,
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

struct PackA;
impl PackContent for PackA {
    fn physics(&self) -> PackPhysics {
        PackPhysics {
            materials: vec![(
                MaterialId("demo:tile".into()),
                MaterialDef {
                    static_friction: 0.5,
                    kinetic_friction: 0.4,
                    restitution: 0.0,
                },
            )],
            block_materials: vec![("demo:tile".into(), MaterialId("demo:tile".into()))],
            pair_overrides: vec![MaterialPairOverride {
                pair: (
                    MaterialId("base:player".into()),
                    MaterialId("demo:tile".into()),
                ),
                effective: MaterialDef {
                    static_friction: 0.5,
                    kinetic_friction: 0.4,
                    restitution: 0.0,
                },
                source_pack: String::new(),
            }],
        }
    }
}

struct PackB;
impl PackContent for PackB {
    fn physics(&self) -> PackPhysics {
        PackPhysics {
            materials: Vec::new(),
            block_materials: Vec::new(),
            pair_overrides: vec![MaterialPairOverride {
                pair: (
                    MaterialId("base:player".into()),
                    MaterialId("demo:tile".into()),
                ),
                effective: MaterialDef {
                    static_friction: 0.3,
                    kinetic_friction: 0.2,
                    restitution: 0.0,
                },
                source_pack: String::new(),
            }],
        }
    }
}

static PACK_A: PackA = PackA;
static PACK_B: PackB = PackB;
const DEPS_A: &[PackDep] = &[PackDep {
    id: "pack_a",
    min_version: ENGINE_VERSION,
}];

#[test]
fn empty_plan_yields_base_defaults_only() {
    let reg = mw_packs::builtin();
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let phys = reg.build_physics_registry(&empty).unwrap();
    assert!(phys.material(&MaterialId("base:plain".into())).is_some());
    assert!(phys.material(&MaterialId("base:ice".into())).is_some());
    assert!(phys.material(&MaterialId("base:farmland".into())).is_none());
}

#[test]
fn pack_registry_enforces_manifest_deps_for_pair_overrides() {
    let conflict_reg = PackRegistry::new(vec![
        PackEntry {
            manifest: manifest("pack_a", &[]),
            content: &PACK_A,
        },
        PackEntry {
            manifest: manifest("pack_b", &[]),
            content: &PACK_B,
        },
    ]);
    let conflict_plan = resolve_packs(ENGINE_VERSION, &conflict_reg.manifests()).unwrap();
    assert!(matches!(
        conflict_reg.build_physics_registry(&conflict_plan),
        Err(PhysicsError::ConflictingPairOverride { first, second, .. })
            if first == "pack_a" && second == "pack_b"
    ));

    let mut spoof_builder = mw_physics::PhysicsRegistryBuilder::with_defaults();
    let spoof_err = mw_packs::apply_pack_physics(
        &mut spoof_builder,
        "pack_b",
        PackPhysics {
            materials: Vec::new(),
            block_materials: Vec::new(),
            pair_overrides: vec![MaterialPairOverride {
                pair: (
                    MaterialId("base:player".into()),
                    MaterialId("demo:tile".into()),
                ),
                effective: MaterialDef {
                    static_friction: 0.3,
                    kinetic_friction: 0.2,
                    restitution: 0.0,
                },
                source_pack: "pack_a".into(),
            }],
        },
    )
    .unwrap_err();
    assert!(
        matches!(spoof_err, PhysicsError::InvalidValue(_)),
        "expected spoofing rejection, got {spoof_err:?}"
    );

    let dep_reg = PackRegistry::new(vec![
        PackEntry {
            manifest: manifest("pack_a", &[]),
            content: &PACK_A,
        },
        PackEntry {
            manifest: manifest("pack_b", DEPS_A),
            content: &PACK_B,
        },
    ]);
    let dep_plan = resolve_packs(ENGINE_VERSION, &dep_reg.manifests()).unwrap();
    let phys = dep_reg.build_physics_registry(&dep_plan).unwrap();
    let eff = phys
        .resolve_pair_strict(
            &MaterialId("base:player".into()),
            &MaterialId("demo:tile".into()),
        )
        .unwrap();
    assert!((eff.kinetic_friction - 0.2).abs() < 1e-6);
    assert_eq!(phys.override_log().len(), 1);
    assert_eq!(phys.override_log()[0].replaced_pack, "pack_a");
    assert_eq!(phys.override_log()[0].active_pack, "pack_b");
}

#[cfg(feature = "farm")]
#[test]
fn farm_declares_solid_farmland_material_and_no_fake_crop_support() {
    use mw_world::{BlockRegistry, Registry};
    let reg = mw_packs::builtin();
    let plan = resolve_packs(
        ENGINE_VERSION,
        &[reg.get("farm").expect("farm registered").manifest],
    )
    .unwrap();
    let phys = reg.build_physics_registry(&plan).unwrap();
    assert_eq!(
        phys.block_material("base:farmland").map(MaterialId::as_str),
        Some("base:farmland")
    );
    let mut blocks = Registry::new();
    reg.register_blocks(&plan, &mut blocks).unwrap();
    let farmland = blocks.lookup("base:farmland").unwrap();
    assert!(blocks.is_solid(farmland));
    for stage in 1..=4 {
        let crop_name = format!("base:crop_wheat_s{stage}");
        let crop = blocks.lookup(&crop_name).unwrap();
        assert!(!blocks.is_solid(crop), "{crop_name} must be non-solid");
        assert!(
            phys.block_material(&crop_name).is_none(),
            "{crop_name} must not declare ground support material"
        );
    }
}
