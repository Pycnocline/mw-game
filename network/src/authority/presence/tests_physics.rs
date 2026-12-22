//! #2488 联机物理核验、元数据拒收、断线滑行恢复、占座降级与移除空间安全回退单测。
use super::persist::{load_all, save_all, SavedPresence, PRESENCE_MOTION_VERSION};
use super::tests_aboard::rig;
use super::*;
use crate::authority::Aboard;
use crate::dimension::{DimScope, DimensionId};
use mw_save::StateStore;
use mw_wire::{FrameStamp, MotionMode, MotionState, MoveMeta, MAX_REL_SPEED};

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);

fn meta(dim: &str, space: Option<u32>, time_ms: u64, version: u64, mode: MotionMode) -> MoveMeta {
    MoveMeta {
        stamp: FrameStamp::new(dim, space, time_ms, version),
        motion: MotionState {
            mode,
            rel_vel: [0.0; 3],
            constraint_active: mode == MotionMode::Seated,
        },
    }
}

#[test]
fn rejects_cross_dim_stale_future_version_and_unauthorized_modes() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let now = rig.st.world.now_ms();
    let (lease, prev_seq, pose, version) = {
        let cur = &rig.st.presence.0[&ME];
        (cur.lease, cur.last_input.sequence, cur.pose, cur.version)
    };
    let mv = PlayerMove {
        lease,
        sequence: prev_seq + 1,
        pose: Some(pose),
    };
    let sp = pose.aboard.map(|a| a.space);

    // 跨维度同号空间必须拒绝。
    let cross = meta("expedition:deep", sp, now, version, MotionMode::Passive);
    assert!(rig
        .st
        .update_presence_ext(&TICKET, &DimScope::main(), mv, Some(&cross))
        .is_err());

    // 空间编号不一致必须拒绝。
    let wrong_sp = meta(
        DimensionId::main().as_str(),
        Some(sp.unwrap() + 1),
        now,
        version,
        MotionMode::Passive,
    );
    assert!(rig
        .st
        .update_presence_ext(&TICKET, &DimScope::main(), mv, Some(&wrong_sp))
        .is_err());

    // 未来时间戳必须拒绝。
    let future = meta(
        DimensionId::main().as_str(),
        sp,
        now + 5_000,
        version,
        MotionMode::Passive,
    );
    assert!(rig
        .st
        .update_presence_ext(&TICKET, &DimScope::main(), mv, Some(&future))
        .is_err());

    // 推进世界时刻并接受一次合法上报，随后测试过期时间戳与回退版本。
    rig.wait(200);
    let now2 = rig.st.world.now_ms();
    let good = meta(
        DimensionId::main().as_str(),
        sp,
        now2,
        version,
        MotionMode::Passive,
    );
    let next_mv = PlayerMove {
        lease,
        sequence: prev_seq + 1,
        pose: Some(PlayerPose { yaw: 0.5, ..pose }),
    };
    let (_, reply_meta) =
        rig.st
            .update_presence_ext(&TICKET, &DimScope::main(), next_mv, Some(&good))?;
    let reply_meta = reply_meta.expect("ext reply meta");
    assert_eq!(reply_meta.stamp.dim, DimensionId::main().as_str());
    assert_eq!(reply_meta.stamp.space, sp);

    // 过期时间戳被拒绝。
    let stale_t = meta(
        DimensionId::main().as_str(),
        sp,
        now2.saturating_sub(1),
        reply_meta.stamp.version,
        MotionMode::Passive,
    );
    let mv2 = PlayerMove {
        lease,
        sequence: next_mv.sequence + 1,
        pose: Some(PlayerPose { yaw: 0.6, ..pose }),
    };
    assert!(rig
        .st
        .update_presence_ext(&TICKET, &DimScope::main(), mv2, Some(&stale_t))
        .is_err());

    // 版本回退被拒绝。
    let stale_v = meta(
        DimensionId::main().as_str(),
        sp,
        now2,
        0,
        MotionMode::Passive,
    );
    assert!(rig
        .st
        .update_presence_ext(&TICKET, &DimScope::main(), mv2, Some(&stale_v))
        .is_err());

    // 未受约束时自报 Seated 或超速覆盖会被服务端拒收（保留原权威位姿）。
    let fake_seat = MoveMeta {
        stamp: FrameStamp::new(
            DimensionId::main().as_str(),
            sp,
            now2,
            reply_meta.stamp.version,
        ),
        motion: MotionState {
            mode: MotionMode::Seated,
            rel_vel: [0.0; 3],
            constraint_active: true,
        },
    };
    let shifted = PlayerMove {
        lease,
        sequence: next_mv.sequence + 2,
        pose: Some(PlayerPose {
            aboard: Some(Aboard {
                feet: [
                    pose.aboard.unwrap().feet[0] + 1.0,
                    pose.aboard.unwrap().feet[1],
                    pose.aboard.unwrap().feet[2],
                ],
                ..pose.aboard.unwrap()
            }),
            ..pose
        }),
    };
    let (resp, _) =
        rig.st
            .update_presence_ext(&TICKET, &DimScope::main(), shifted, Some(&fake_seat))?;
    assert_eq!(resp.pose.aboard.unwrap().feet, pose.aboard.unwrap().feet);

    let fake_speed = MoveMeta {
        motion: MotionState {
            mode: MotionMode::Active,
            rel_vel: [MAX_REL_SPEED * 0.5, 0.0, 0.0],
            constraint_active: false,
        },
        ..fake_seat
    };
    let shifted2 = PlayerMove {
        sequence: shifted.sequence + 1,
        ..shifted
    };
    let (resp2, _) =
        rig.st
            .update_presence_ext(&TICKET, &DimScope::main(), shifted2, Some(&fake_speed))?;
    assert_eq!(resp2.pose.aboard.unwrap().feet, pose.aboard.unwrap().feet);
    Ok(())
}

#[test]
fn persistence_round_trip_and_removed_space_falls_back_safely() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut reg = mw_world::Registry::new();
    let _ = reg.register(mw_world::BlockDef::solid("base:stone", 1));
    let mut store = mw_save::DirStore::create(dir.path(), &reg, Default::default())?;

    let saved = SavedPresence {
        version: PRESENCE_MOTION_VERSION,
        dim: DimensionId::main().as_str().to_owned(),
        time_ms: 4_200,
        seq_version: 9,
        feet: [12.5, 64.0, -3.5],
        yaw: 1.2,
        pitch: -0.3,
        aboard: Some(Aboard {
            space: 77,
            feet: [470.5, 3.0, 5.5],
            yaw: 0.4,
            pitch: 0.0,
        }),
        rel_vel: [2.5, 0.0, -0.5],
        mode: MotionMode::Passive,
    };
    let map = [(ME, saved.clone())].into();
    save_all(&mut store, &map)?;
    let loaded = load_all(&mut store)?;
    assert_eq!(loaded.get(&ME), Some(&saved));

    // 原空间 77 已移除：重登时不得把局部坐标 [470.5, 3.0, 5.5] 当作主世界坐标。
    let mut rig = rig(&[], &[])?;
    let mut removed = saved;
    removed.aboard.as_mut().unwrap().space = 9999;
    rig.st.note_logout(ME);
    rig.st.leave(ME);
    rig.st.decks.saved_players.insert(ME, removed);
    let rejoin = rig
        .st
        .update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    assert!(rejoin.pose.aboard.is_none());
    assert!(
        rejoin.pose.feet[0] < 100.0,
        "不得将局部坐标当作主世界坐标：{:?}",
        rejoin.pose.feet
    );

    // 破坏版本或非有限数必须显式拒读。
    store.write_state(
        super::persist::PRESENCE_MOTION_DOMAIN,
        b"id=1 v=99 dim=base:overworld t=0 ver=0 pos=0,0,0 look=0,0 vel=0,0,0 mode=0\n",
    )?;
    assert!(load_all(&mut store).is_err());
    store.write_state(
        super::persist::PRESENCE_MOTION_DOMAIN,
        b"id=1 v=1 dim=base:overworld t=0 ver=0 pos=nan,0,0 look=0,0 vel=0,0,0 mode=0\n",
    )?;
    assert!(load_all(&mut store).is_err());
    Ok(())
}

#[test]
fn disconnect_rejoin_on_spinning_ring_tracks_new_ring_pose() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let saved_local = rig.st.presence.0[&ME].pose.aboard.unwrap();
    let before_world = rig.feet();

    rig.st.note_logout(ME);
    rig.st.leave(ME);
    // 玩家离线期间空间站继续旋转 2 秒。
    rig.wait(2_000);

    let rejoin = rig
        .st
        .update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    assert_eq!(rejoin.pose.aboard.unwrap().space, saved_local.space);
    let dist = (0..3)
        .map(|i| (rejoin.pose.feet[i] - before_world[i]).powi(2))
        .sum::<f32>()
        .sqrt();
    assert!(
        dist > 4.0,
        "离线期间站体旋转后重连应跟随新位置：dist={dist}"
    );
    Ok(())
}
