//! 端到端接线验证：模组材质数据改变游戏内玩家滑行距离，权威受力队列按游戏时间推进玩家运动。
use crate::mock::{cfg, settle};
use mw_packs::PackPhysics;
use mw_physics::{ForceRequest, MaterialDef, MaterialId, MaterialPairOverride, PhysicsError};
use mw_play::{GameplayPack, PackConfig, VoxelGame, LOCAL_PLAYER};
use mw_player::FrameInput;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry};
use std::collections::BTreeSet;

struct SurfaceSlidePack {
    block: &'static str,
    mat: &'static str,
    mu_k: f32,
}

impl GameplayPack for SurfaceSlidePack {
    fn id(&self) -> &'static str {
        "test:surface_slide"
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registry
            .register(BlockDef::solid(self.block, 1))
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    }

    fn physics(&self) -> PackPhysics {
        let mat_id = MaterialId(self.mat.to_owned());
        let player_id = MaterialId("base:player".to_owned());
        let def = MaterialDef {
            static_friction: self.mu_k + 0.05,
            kinetic_friction: self.mu_k,
            restitution: 0.0,
        };
        PackPhysics {
            materials: vec![(mat_id.clone(), def)],
            block_materials: vec![(self.block.to_owned(), mat_id.clone())],
            pair_overrides: vec![MaterialPairOverride {
                pair: (player_id, mat_id),
                effective: def,
                source_pack: String::new(),
            }],
        }
    }
}

fn measure_slide_with_pack(mu_k: f32) -> f32 {
    let block_name = "test:custom_floor";
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        23,
        cfg(),
        Default::default(),
        PackConfig {
            packs: vec![Box::new(SurfaceSlidePack {
                block: block_name,
                mat: "test:custom_mat",
                mu_k,
            })],
            ..PackConfig::sandbox_only()
        },
    )
    .unwrap();
    // 确认单机宿主启动时已将模组材质冻结进运行期物理注册表。
    let bound = g
        .physics_registry()
        .block_material(block_name)
        .expect("custom block material must be frozen");
    assert_eq!(bound.as_str(), "test:custom_mat");

    settle(&mut g);
    let floor = g.registry().lookup(block_name).unwrap();
    let base = g.player().body.pos;
    let fy = base.y.floor() as i32 - 1;
    let fx = base.x.floor() as i32;
    let fz = base.z.floor() as i32;
    for dx in -2..=24 {
        for dz in -2..=2 {
            g.set_block(BlockPos::new(fx + dx, fy, fz + dz), floor)
                .unwrap();
            for dy in 1..=3 {
                g.set_block(BlockPos::new(fx + dx, fy + dy, fz + dz), mw_world::AIR)
                    .unwrap();
            }
        }
    }
    settle(&mut g);
    assert!(g.player().body.on_ground);
    let x0 = g.player().body.pos.x;
    g.player_mut().body.vel = glam::Vec3::new(4.0, 0.0, 0.0);
    for _ in 0..180 {
        g.frame(&FrameInput::default(), 1.0 / 60.0);
    }
    (g.player().body.pos.x - x0) as f32
}

#[test]
fn mod_material_data_changes_singleplayer_slide_distance() {
    let grippy = measure_slide_with_pack(0.4);
    let slick = measure_slide_with_pack(0.2);
    assert!(
        slick > grippy * 1.5,
        "halving kinetic friction via pack data must increase player slide distance: slick={slick}, grippy={grippy}"
    );
}

#[test]
fn force_queue_settles_impulses_and_sustained_forces_in_game_time() {
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        31,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    settle(&mut g);
    let start_pos = g.player().body.pos;
    let start_vel = g.player().body.vel;
    let now = g.global_time_ms();

    // 一次性冲量：首次接收入队，重复 (caller_pack, op_seq) 幂等忽略。
    let impulse = ForceRequest::Impulse {
        target_id: LOCAL_PLAYER,
        caller_pack: "test:force".into(),
        op_seq: 1,
        at_local: None,
        impulse_local: [6.0, 0.0, 0.0],
    };
    assert!(g.submit_force(impulse.clone()).unwrap());
    assert!(!g.submit_force(impulse).unwrap());
    assert_eq!(g.pending_impulse_count(), 1);

    // 推进一帧后，冲量已结算并清空，玩家沿 +X 加速且产生位移。
    g.frame(&FrameInput::default(), 0.05);
    assert_eq!(g.pending_impulse_count(), 0);
    assert!(
        g.player().body.pos.x > start_pos.x,
        "impulse must move player"
    );
    let settled = g
        .last_force_settlements()
        .iter()
        .find(|s| s.target_id == LOCAL_PLAYER)
        .expect("player force settlement must be recorded");
    assert!((settled.delta_vel_local[0] - 6.0).abs() < 1e-6);
    assert_eq!(start_vel.x, 0.0);

    // 未登记目标或无权包必须拒绝。
    let err = g
        .submit_force(ForceRequest::Impulse {
            target_id: 9999,
            caller_pack: "test:force".into(),
            op_seq: 2,
            at_local: None,
            impulse_local: [1.0, 0.0, 0.0],
        })
        .unwrap_err();
    assert!(matches!(err, PhysicsError::PermissionDeniedOrStale(9999)));

    let allowed: BTreeSet<String> = ["test:owner".into()].into_iter().collect();
    g.register_force_target(77, 2.0, Some(allowed)).unwrap();
    let denied = g
        .submit_force(ForceRequest::Impulse {
            target_id: 77,
            caller_pack: "test:stranger".into(),
            op_seq: 3,
            at_local: None,
            impulse_local: [2.0, 0.0, 0.0],
        })
        .unwrap_err();
    assert!(matches!(denied, PhysicsError::PermissionDeniedOrStale(77)));

    // 持续力：无论按 10x50ms 还是 25x20ms 分段，累计速度增量均为 6 * 0.5 / 2 = 1.5。
    let run_sustained = |step_dt: f32, steps: usize| -> f64 {
        let mut sim = VoxelGame::open_with_packs(
            &Default::default(),
            None,
            37,
            cfg(),
            Default::default(),
            PackConfig::sandbox_only(),
        )
        .unwrap();
        let allowed_all: BTreeSet<String> = ["test:owner".into()].into_iter().collect();
        sim.register_force_target(77, 2.0, Some(allowed_all))
            .unwrap();
        let t0 = sim.global_time_ms();
        sim.submit_force(ForceRequest::Force {
            target_id: 77,
            caller_pack: "test:owner".into(),
            op_seq: 10,
            start_ms: t0,
            expires_at_ms: t0 + 500,
            at_local: None,
            force_local: [6.0, 0.0, 0.0],
        })
        .unwrap();
        assert_eq!(sim.active_force_count(), 1);
        let mut total_dv = 0.0;
        for _ in 0..steps {
            sim.frame(&FrameInput::default(), step_dt);
            if let Some(s) = sim
                .last_force_settlements()
                .iter()
                .find(|s| s.target_id == 77)
            {
                total_dv += s.delta_vel_local[0];
            }
        }
        assert_eq!(sim.active_force_count(), 0);
        total_dv
    };
    let dv_50 = run_sustained(0.05, 11);
    let dv_20 = run_sustained(0.02, 26);
    assert!((dv_50 - 1.5).abs() < 1e-6, "dv_50={dv_50}");
    assert!((dv_20 - 1.5).abs() < 1e-6, "dv_20={dv_20}");
    let _ = now;
}
