//! #2675 服务端接线测试：冻结物理注册表、权威受力队列结算、管道化路径 `MoveMeta` 核验。
use super::tests_aboard::rig;
use super::*;
use crate::authority::pack_wire::physics_registry as server_physics_registry;
use crate::dimension::{DimScope, DimensionId};
use mw_physics::{ForceRequest, MaterialId, PhysicsError};
use mw_runtime::{resolve_packs, ENGINE_VERSION};
use mw_wire::{FrameStamp, MotionMode, MotionState, MoveMeta, PathStep, PlayerPath, MAX_REL_SPEED};
use std::collections::BTreeSet;

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);

#[test]
fn server_freezes_default_physics_registry_and_resolves_ground_material() -> Result<()> {
    let rig = rig(&[], &[])?;
    let empty = resolve_packs(ENGINE_VERSION, &[]).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let expected = server_physics_registry(&empty)?;
    assert_eq!(rig.st.physics_registry(), &expected);
    let (mat_id, mat_def) = rig.st.ground_material(None, [0.5, 1.0, 0.5]);
    assert_eq!(mat_id, MaterialId("base:plain".to_owned()));
    assert!(mat_def.kinetic_friction > 0.0);
    Ok(())
}

#[test]
fn server_force_queue_accelerates_player_and_cleans_up_on_leave() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    let t0 = rig.st.world.now_ms();
    // 玩家入场时已登记进受力目标表。
    let impulse = ForceRequest::Impulse {
        target_id: ME.0,
        caller_pack: "test:force".into(),
        op_seq: 1,
        at_local: None,
        impulse_local: [4.0, 0.0, 0.0],
    };
    assert!(rig.st.submit_force(impulse.clone())?);
    assert!(!rig.st.submit_force(impulse)?);
    assert_eq!(rig.st.pending_impulse_count(), 1);

    rig.st
        .world
        .advance(50)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    rig.st.step_forces()?;
    assert_eq!(rig.st.pending_impulse_count(), 0);
    assert_eq!(rig.st.last_force_settlements().len(), 1);
    let entry = &rig.st.presence.0[&ME];
    assert!(
        (entry.rel_vel[0] - 4.0).abs() < 1e-4,
        "rel_vel={:?}",
        entry.rel_vel
    );
    assert!(entry.version >= 1);

    // 持续力跨两段结算并在到期后自动清空。
    rig.st.submit_force(ForceRequest::Force {
        target_id: ME.0,
        caller_pack: "test:force".into(),
        op_seq: 2,
        start_ms: rig.st.world.now_ms(),
        expires_at_ms: rig.st.world.now_ms() + 100,
        at_local: None,
        force_local: [0.0, 0.0, 10.0],
    })?;
    assert_eq!(rig.st.active_force_count(), 1);
    rig.st
        .world
        .advance(50)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    rig.st.step_forces()?;
    rig.st
        .world
        .advance(50)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    rig.st.step_forces()?;
    assert_eq!(rig.st.active_force_count(), 0);
    assert!((rig.st.presence.0[&ME].rel_vel[2] - 1.0).abs() < 1e-4);

    // 自定义目标可按白名单登记；离场后玩家从目标表移除，后续施力必须被拒。
    let allowed: BTreeSet<String> = ["test:owner".into()].into_iter().collect();
    rig.st.register_force_target(77, 2.0, Some(allowed))?;
    assert!(rig
        .st
        .submit_force(ForceRequest::Impulse {
            target_id: 77,
            caller_pack: "test:stranger".into(),
            op_seq: 9,
            at_local: None,
            impulse_local: [1.0, 0.0, 0.0],
        })
        .is_err());
    rig.st.leave(ME);
    let err = rig
        .st
        .submit_force(ForceRequest::Impulse {
            target_id: ME.0,
            caller_pack: "test:force".into(),
            op_seq: 3,
            at_local: None,
            impulse_local: [1.0, 0.0, 0.0],
        })
        .unwrap_err();
    assert!(matches!(err, PhysicsError::PermissionDeniedOrStale(1)));
    let _ = t0;
    Ok(())
}

#[test]
fn follow_path_ext_honors_meta_anti_cheat_and_tolerates_stale_pipeline_stamp() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    let (lease, pose, now, version) = {
        let cur = &rig.st.presence.0[&ME];
        (cur.lease, cur.pose, rig.st.world.now_ms(), cur.version)
    };
    let path = PlayerPath {
        lease,
        turn: 0,
        unsettled: false,
        steps: vec![PathStep {
            sequence: 1,
            age_ms: 0,
            pose: PlayerPose { yaw: 0.3, ..pose },
        }],
    };
    let good = MoveMeta {
        stamp: FrameStamp::new(DimensionId::main().as_str(), None, now, version),
        motion: MotionState {
            mode: MotionMode::Passive,
            rel_vel: [0.0; 3],
            constraint_active: false,
        },
    };
    let (reply, out_meta) =
        rig.st
            .follow_path_ext(&TICKET, &DimScope::main(), &path, Some(&good))?;
    let out_meta = out_meta.expect("follow_path_ext must echo MoveMeta");
    assert_eq!(out_meta.stamp.dim, DimensionId::main().as_str());
    assert_eq!(reply.sequence, 1);

    // 跨维度元数据必须拒绝。
    let cross = MoveMeta {
        stamp: FrameStamp::new("expedition:deep", None, now, version),
        motion: good.motion,
    };
    assert!(rig
        .st
        .follow_path_ext(&TICKET, &DimScope::main(), &path, Some(&cross))
        .is_err());

    // 伪造超速在新鲜戳记下被防作弊拦截（不采纳新步）。
    let path2 = PlayerPath {
        steps: vec![PathStep {
            sequence: 2,
            age_ms: 0,
            pose: PlayerPose {
                feet: [pose.feet[0] + 0.1, pose.feet[1], pose.feet[2]],
                ..pose
            },
        }],
        ..path
    };
    let fake_speed = MoveMeta {
        stamp: FrameStamp::new(
            DimensionId::main().as_str(),
            None,
            rig.st.world.now_ms(),
            out_meta.stamp.version,
        ),
        motion: MotionState {
            mode: MotionMode::Active,
            rel_vel: [MAX_REL_SPEED * 0.5, 0.0, 0.0],
            constraint_active: false,
        },
    };
    let (rej_reply, _) =
        rig.st
            .follow_path_ext(&TICKET, &DimScope::main(), &path2, Some(&fake_speed))?;
    assert_eq!(rej_reply.sequence, 1, "unauthorized speed must reject step");

    // 管道化旧版本戳记携带正常步子：忽略旧声明而不误断线，仍可刷新出最新戳记。
    let stale_meta = MoveMeta {
        stamp: FrameStamp::new(DimensionId::main().as_str(), None, 0, 0),
        motion: MotionState {
            mode: MotionMode::Seated,
            rel_vel: [0.0; 3],
            constraint_active: true,
        },
    };
    let (ok_reply, refreshed) =
        rig.st
            .follow_path_ext(&TICKET, &DimScope::main(), &path2, Some(&stale_meta))?;
    let refreshed = refreshed.expect("must return refreshed stamp");
    assert_eq!(
        ok_reply.sequence, 1,
        "stale version must not accept unverified turn-away step"
    );
    assert!(refreshed.stamp.version >= out_meta.stamp.version);
    Ok(())
}
