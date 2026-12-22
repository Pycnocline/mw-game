//! #2492 权威受力请求队列、冲量幂等、持续力分段与只读查询验收测试。
use mw_physics::contact::ContactInput;
use mw_physics::{
    query_contact, query_frame_sample, query_gravity, ContactState, ForceQueue, ForceRequest,
    FrameSample, MaterialDef, MaterialId, PhysicsError, StepClock, TargetTable, UniformGravity,
    FIXED_DT,
};
use std::collections::BTreeSet;

fn mat(id: &str) -> MaterialId {
    MaterialId(id.to_owned())
}

fn impulse(target_id: u64, pack: &str, op_seq: u64, ix: f32) -> ForceRequest {
    ForceRequest::Impulse {
        target_id,
        caller_pack: pack.into(),
        op_seq,
        at_local: None,
        impulse_local: [ix, 0.0, 0.0],
    }
}

#[test]
fn impulse_idempotency_and_authority_checks() {
    let mut auth = TargetTable::new();
    let allow = BTreeSet::from(["pack_ok".to_owned(), "pack_b".to_owned()]);
    auth.register(10, 2.0, Some(allow)).unwrap();

    let mut q = ForceQueue::new();
    assert!(q
        .submit(0, 1, impulse(10, "pack_ok", 1, 6.0), &auth)
        .unwrap());
    assert!(
        !q.submit(0, 1, impulse(10, "pack_ok", 1, 6.0), &auth)
            .unwrap(),
        "resend must not stack"
    );
    assert_eq!(
        q.submit(0, 0, impulse(10, "pack_denied", 1, 6.0), &auth),
        Err(PhysicsError::PermissionDeniedOrStale(10))
    );
    assert_eq!(
        q.submit(0, 0, impulse(999, "pack_ok", 2, 1.0), &auth),
        Err(PhysicsError::PermissionDeniedOrStale(999))
    );

    let out = q.settle_interval(0.0, FIXED_DT, &auth).unwrap();
    assert_eq!(out.len(), 1);
    assert!((out[0].delta_vel_local[0] - 3.0).abs() < 1e-12);
    assert_eq!(out[0].applied_ops, vec![("pack_ok".into(), 1)]);
}

#[test]
fn continuous_force_matches_across_scheduling_splits_and_expires() {
    let mut auth = TargetTable::new();
    auth.register(10, 2.0, None).unwrap();

    let invalid = ForceRequest::Force {
        target_id: 10,
        caller_pack: "pack_ok".into(),
        op_seq: 1,
        start_ms: 500,
        expires_at_ms: 500,
        at_local: None,
        force_local: [6.0, 0.0, 0.0],
    };
    let mut bad_q = ForceQueue::new();
    assert!(matches!(
        bad_q.submit(0, 0, invalid, &auth),
        Err(PhysicsError::InvalidValue(_))
    ));

    for steps in [60_u64, 10, 2] {
        let mut fq = ForceQueue::new();
        let req = ForceRequest::Force {
            target_id: 10,
            caller_pack: "pack_ok".into(),
            op_seq: 9,
            start_ms: 0,
            expires_at_ms: 500,
            at_local: None,
            force_local: [6.0, 0.0, 0.0],
        };
        assert!(fq.submit(0, 0, req.clone(), &auth).unwrap());
        assert!(!fq.submit(0, 0, req, &auth).unwrap());
        let mut dv = 0.0_f64;
        for i in 0..steps {
            let t0 = (i as f64) * 0.5 / (steps as f64);
            let t1 = ((i + 1) as f64) * 0.5 / (steps as f64);
            for s in fq.settle_interval(t0, t1, &auth).unwrap() {
                dv += s.delta_vel_local[0];
            }
        }
        assert!((dv - 1.5).abs() < 1e-12, "steps={steps} dv={dv}");
        assert_eq!(fq.active_force_count(), 0);
        assert!(fq.settle_interval(0.5, 1.0, &auth).unwrap().is_empty());
    }
}

#[test]
fn settlement_order_stale_target_and_readonly_queries() {
    let mut auth = TargetTable::new();
    auth.register(10, 2.0, None).unwrap();

    let mut q = ForceQueue::new();
    q.submit(20, 0, impulse(10, "pack_ok", 5, 1.0), &auth)
        .unwrap();
    q.submit(10, 2, impulse(10, "pack_b", 1, 1.0), &auth)
        .unwrap();
    q.submit(10, 1, impulse(10, "pack_ok", 2, 1.0), &auth)
        .unwrap();

    let clock = StepClock::new(0);
    let secs = |s: u64| {
        let t = clock.time_at_step(s);
        (t.ms as f64 + t.part) / 1000.0
    };
    let settled = q.settle_interval(secs(0), secs(6), &auth).unwrap();
    assert_eq!(
        settled[0].applied_ops,
        vec![
            ("pack_ok".into(), 2),
            ("pack_b".into(), 1),
            ("pack_ok".into(), 5),
        ]
    );

    q.submit(60, 0, impulse(10, "pack_ok", 99, 10.0), &auth)
        .unwrap();
    auth.set_alive(10, false);
    let stale = q.settle_interval(0.05, 0.1, &auth).unwrap();
    assert_eq!(stale[0].delta_vel_local, [0.0; 3]);
    assert_eq!(
        stale[0].rejected,
        vec![(
            "pack_ok".into(),
            99,
            PhysicsError::PermissionDeniedOrStale(10)
        )]
    );

    let g = query_gravity(&UniformGravity::overworld(), "base:overworld", [0.0; 3], 0);
    assert_eq!(g.accel, [0.0, -20.0, 0.0]);
    assert!(query_frame_sample(&FrameSample::stationary(0, g.accel))
        .unwrap()
        .is_stationary());
    let c = query_contact(&ContactInput {
        contacting: false,
        mass: 1.0,
        dt: FIXED_DT as f32,
        normal_local: [0.0, 1.0, 0.0],
        normal_load: 0.0,
        rel_vel_local: [0.0; 3],
        external_tangent_impulse: [0.0; 3],
        material_a: mat("base:player"),
        material_b: mat("base:plain"),
        effective: MaterialDef {
            static_friction: 0.9,
            kinetic_friction: 0.75,
            restitution: 0.0,
        },
    })
    .unwrap();
    assert_eq!(c.state, ContactState::None);
}
