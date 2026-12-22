//! 空装配计划普通世界物理、双地砖材质声明与单机注册表一致性测试。
use crate::mock::{cfg, settle};
use mw_packs::PackPhysics;
use mw_physics::contact::{normal_load_from_accel, solve_contact, ContactInput};
use mw_physics::{MaterialDef, MaterialId, MaterialPairOverride, FIXED_DT};
use mw_play::{build_physics_with, physics_registry, GameplayPack, PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_runtime::{resolve_packs, ENGINE_VERSION};
use mw_world::{BlockPos, BlockRegistry};

struct TwoTilePack {
    mu_a: f32,
    mu_b: f32,
}

impl GameplayPack for TwoTilePack {
    fn id(&self) -> &'static str {
        "test:two_tiles"
    }

    fn physics(&self) -> PackPhysics {
        let probe = MaterialId("test:probe".into());
        let a = MaterialId("test:tile_a".into());
        let b = MaterialId("test:tile_b".into());
        PackPhysics {
            materials: vec![
                (
                    probe.clone(),
                    MaterialDef {
                        static_friction: 1.0,
                        kinetic_friction: 1.0,
                        restitution: 0.0,
                    },
                ),
                (
                    a.clone(),
                    MaterialDef {
                        static_friction: self.mu_a + 0.1,
                        kinetic_friction: self.mu_a,
                        restitution: 0.0,
                    },
                ),
                (
                    b.clone(),
                    MaterialDef {
                        static_friction: self.mu_b + 0.1,
                        kinetic_friction: self.mu_b,
                        restitution: 0.0,
                    },
                ),
            ],
            block_materials: vec![
                ("test:floor_a".into(), a.clone()),
                ("test:floor_b".into(), b.clone()),
            ],
            pair_overrides: vec![
                MaterialPairOverride {
                    pair: (probe.clone(), a),
                    effective: MaterialDef {
                        static_friction: self.mu_a + 0.1,
                        kinetic_friction: self.mu_a,
                        restitution: 0.0,
                    },
                    source_pack: String::new(),
                },
                MaterialPairOverride {
                    pair: (probe, b),
                    effective: MaterialDef {
                        static_friction: self.mu_b + 0.1,
                        kinetic_friction: self.mu_b,
                        restitution: 0.0,
                    },
                    source_pack: String::new(),
                },
            ],
        }
    }
}

fn slide_on(pack_phys: &mw_physics::PhysicsRegistry, block: &str) -> f64 {
    let probe = MaterialId("test:probe".into());
    let mat = pack_phys.block_material_or_default(block);
    let effective = pack_phys.resolve_pair_strict(&probe, &mat).unwrap();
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
            material_b: mat.clone(),
            effective,
        })
        .unwrap();
        vx += f64::from(res.friction_impulse[0]);
        x += vx * FIXED_DT;
    }
    x
}

#[test]
fn empty_pack_plan_overworld_jumps_lands_and_slides_on_ice() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        11,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let enabled: Vec<_> = g.pack_plan().ordered.iter().map(|m| m.id).collect();
    println!("enabled packs: {enabled:?}");
    assert!(enabled.is_empty(), "runtime pack plan must be empty");

    // 铺设测试平台：普通石块与冰面各一段，确保脚下可站立并可比较滑行距离。
    settle(&mut g);
    let stone = g.registry().lookup("base:stone").unwrap();
    let ice = g.registry().lookup("base:ice").unwrap();
    let base = g.player().body.pos;
    let fy = base.y.floor() as i32 - 1;
    let fx = base.x.floor() as i32;
    let fz = base.z.floor() as i32;
    for dx in -2..=12 {
        for dz in -2..=2 {
            g.set_block(BlockPos::new(fx + dx, fy, fz + dz), stone)
                .unwrap();
            for dy in 1..=3 {
                g.set_block(BlockPos::new(fx + dx, fy + dy, fz + dz), mw_world::AIR)
                    .unwrap();
            }
        }
    }
    settle(&mut g);
    assert!(g.player().body.on_ground);
    let y0 = g.player().body.pos.y;
    g.frame(
        &FrameInput {
            movement: mw_player::MoveInput {
                jump: true,
                ..Default::default()
            },
            ..FrameInput::default()
        },
        0.05,
    );
    assert!(g.player().body.pos.y > y0, "player must jump in empty plan");
    settle(&mut g);
    assert!(g.player().body.on_ground, "player must land cleanly");

    // 掉落物在空装配计划下也能落到实体平台并停稳。
    let platform_top = (fy + 1) as f32;
    let drop_pos = [fx as f32 + 4.5, platform_top + 2.0, fz as f32 + 0.5];
    assert!(
        g.drop_by_key(drop_pos, "stone", 1),
        "base stone item must exist in empty pack plan"
    );
    for _ in 0..180 {
        g.frame(&FrameInput::default(), 0.016);
    }
    let drop = g
        .loose_items()
        .next()
        .expect("dropped stone must remain on the platform");
    assert!(
        drop.pos[1] >= platform_top - 0.05 && drop.pos[1] <= platform_top + 0.5,
        "drop must rest on solid platform top={platform_top}, got pos={:?}",
        drop.pos
    );
    let speed =
        (drop.vel[0] * drop.vel[0] + drop.vel[1] * drop.vel[1] + drop.vel[2] * drop.vel[2]).sqrt();
    assert!(
        speed < 0.05,
        "drop must stop on platform, got vel={:?}",
        drop.vel
    );

    let stone_slide = {
        g.player_mut().body.vel = glam::Vec3::new(4.0, 0.0, 0.0);
        let x0 = g.player().body.pos.x;
        for _ in 0..80 {
            g.frame(&FrameInput::default(), 0.016);
        }
        g.player().body.pos.x - x0
    };
    for dx in -2..=16 {
        for dz in -2..=2 {
            g.set_block(BlockPos::new(fx + dx, fy, fz + dz), ice)
                .unwrap();
        }
    }
    settle(&mut g);
    let ice_slide = {
        g.player_mut().body.vel = glam::Vec3::new(4.0, 0.0, 0.0);
        let x0 = g.player().body.pos.x;
        for _ in 0..80 {
            g.frame(&FrameInput::default(), 0.016);
        }
        g.player().body.pos.x - x0
    };
    assert!(
        ice_slide > stone_slide * 3.0,
        "ice must slide farther than stone: ice={ice_slide}, stone={stone_slide}"
    );
}

#[test]
fn play_host_builds_same_physics_registry_and_swaps_tile_slides_by_data() {
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let expected = mw_packs::builtin().build_physics_registry(&empty).unwrap();
    let actual = physics_registry(&empty).unwrap();
    assert_eq!(actual, expected);

    let p1 = build_physics_with(
        &empty,
        &[Box::new(TwoTilePack {
            mu_a: 0.4,
            mu_b: 0.2,
        })],
    )
    .unwrap();
    let p2 = build_physics_with(
        &empty,
        &[Box::new(TwoTilePack {
            mu_a: 0.2,
            mu_b: 0.4,
        })],
    )
    .unwrap();
    assert!((slide_on(&p1, "test:floor_a") - 2.0).abs() <= 0.05);
    assert!((slide_on(&p1, "test:floor_b") - 4.0).abs() <= 0.05);
    assert!((slide_on(&p2, "test:floor_a") - 4.0).abs() <= 0.05);
    assert!((slide_on(&p2, "test:floor_b") - 2.0).abs() <= 0.05);
}
