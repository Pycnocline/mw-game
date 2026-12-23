//! 区块留存与停放解耦、重入唤醒与缓存上限无关性验收测试。

use super::*;
use crate::authority::{hash_ticket, AuthorityGrants, TerrainModule};
use crate::sync::{part_decode_reply, part_encode_request, PartClient, PartPayload, PartStatus};
use mw_runtime::{ActorSpec, MemoryStore, ModuleSet, Residency, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, NameTable};
use std::fs;
use std::sync::Arc;

pub(super) const TICKET: [u8; 32] = [3; 32];
pub(super) const PLAYER: PlayerId = PlayerId(1);
const EPHEMERAL: &str = "base:mote";
const EPHEMERAL_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 250,
    height_mm: 500,
    speed_mm_s: 1200,
    residency: Residency::Ephemeral,
};

pub(super) fn build_state(view: [u8; 2]) -> Result<AuthorityState> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("access");
    let mut hex = String::new();
    for b in hash_ticket(&TICKET) {
        use std::fmt::Write;
        write!(hex, "{b:02x}")?;
    }
    fs::write(
        &file,
        format!("revision 1\n{hex} 1 1 0 0 0\nregion 1 edit -64 -8 -64 64 8 64\n"),
    )?;
    let (_, mut grants) = AuthorityGrants::from_access_file(&file)?;
    grants.set_view_radius(view);
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), Default::default()));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        42,
        0,
        &BTreeSet::new(),
        Default::default(),
        &[(EPHEMERAL, EPHEMERAL_SPEC)],
    )?;
    st.grants = grants;
    Ok(st)
}

pub(super) fn center_feet(c: ChunkPos) -> [f32; 3] {
    [
        (c.x * mw_world::CHUNK_SIZE) as f32 + 8.0,
        (c.y * mw_world::CHUNK_SIZE) as f32 + 8.0,
        (c.z * mw_world::CHUNK_SIZE) as f32 + 8.0,
    ]
}

pub(super) fn move_to(st: &mut AuthorityState, c: ChunkPos) {
    st.grants.track_position(PLAYER, center_feet(c));
    st.reconcile_residency();
}

fn poll_chunk(
    st: &mut AuthorityState,
    client: &mut PartClient,
    pos: ChunkPos,
) -> Result<(PartStatus, Option<PartPayload>)> {
    let req = client.request(&[pos]);
    let raw = part_encode_request(&TICKET, req.have_table, &req.items);
    let reply_raw = st
        .wildlife
        .stream_reply_for_test(&st.grants, TICKET, raw[36..].to_vec())?;
    let decoded = part_decode_reply(&reply_raw, &[pos]).map_err(|e| anyhow!("{e:?}"))?;
    let part = decoded.chunks.into_iter().next().unwrap();
    let payload = part.payload.clone();
    let status = part.status;
    client
        .apply(&req, &reply_raw)
        .map_err(|e| anyhow!("{e:?}"))?;
    Ok((status, payload))
}

#[test]
fn leave_window_parks_while_resident_and_reenter_wakes_without_remount() -> Result<()> {
    let mut st = build_state([1, 1])?;
    let a = ChunkPos::new(2, 0, 0);
    let far = ChunkPos::new(20, 0, 0);
    move_to(&mut st, a);
    let centers = st.active_centers();
    st.install_with_limit(a, Chunk::default(), 65_536, &centers)?;
    let persistent_id = st
        .wildlife
        .spawn_actor_for_test("base:wanderer", [2 * 16_000 + 2000, 2000, 2000]);
    let _ephemeral_id = st
        .wildlife
        .spawn_actor_for_test(EPHEMERAL, [2 * 16_000 + 4000, 2000, 2000]);
    let mut client = PartClient::new(&Default::default());
    let (status, _) = poll_chunk(&mut st, &mut client, a)?;
    assert_eq!(status, PartStatus::Complete);
    assert_eq!(client.mirror().iter().count(), 2);
    assert!(st.wildlife.is_loaded(a));

    // 离开视野后即使上限很大，数据仍驻留但生物立即停放、临时生物立即销毁。
    move_to(&mut st, far);
    assert!(st.resident.contains(&a));
    assert!(st.is_resident(a));
    assert!(!st.wildlife.is_loaded(a));
    let (active, parked) = st.wildlife.actor_ledger_for_test();
    assert!(active.is_empty());
    assert_eq!(parked.len(), 1);
    assert_eq!(parked[0].0, persistent_id);

    // 返回视野无需重新挂载，常驻生物立即唤醒并重新发布生成增量，临时生物不复活。
    move_to(&mut st, a);
    assert!(st.wildlife.is_loaded(a));
    let (active, parked) = st.wildlife.actor_ledger_for_test();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].0, persistent_id);
    assert!(parked.is_empty());
    let (status, payload) = poll_chunk(&mut st, &mut client, a)?;
    assert_eq!(status, PartStatus::NoAccess);
    assert!(matches!(payload, Some(PartPayload::Revoked { .. })));
    let (status, payload) = poll_chunk(&mut st, &mut client, a)?;
    assert_eq!(status, PartStatus::Complete);
    assert!(matches!(
        payload,
        Some(PartPayload::Snapshot { entities, .. })
            if entities.len() == 1 && entities[0].0 == persistent_id
    ));
    let seen: Vec<_> = client.mirror().iter().map(|(&id, _)| id).collect();
    assert_eq!(seen, vec![persistent_id]);
    Ok(())
}

#[test]
fn resident_limit_does_not_change_actor_state() -> Result<()> {
    let run = |limit: usize| -> Result<_> {
        let mut st = build_state([1, 1])?;
        // 使用非出生块，便于小上限路径真实淘汰并重新挂载。
        let a = ChunkPos::new(2, 0, 0);
        let b = ChunkPos::new(12, 0, 0);
        move_to(&mut st, a);
        let centers = st.active_centers();
        st.install_with_limit(a, Chunk::default(), limit, &centers)?;
        st.wildlife
            .spawn_actor_for_test("base:wanderer", [2 * 16_000 + 2000, 2000, 2000]);
        st.wildlife
            .spawn_actor_for_test(EPHEMERAL, [2 * 16_000 + 4000, 2000, 2000]);
        for _ in 0..3 {
            st.world.step().unwrap();
            st.reconcile_residency();
            st.wildlife.tick(st.world.tick_ms().into())?;
        }
        // 移到远方 b；小上限下挂载 b 会淘汰 a，大上限下 a 仍留在内存。
        move_to(&mut st, b);
        let centers = st.active_centers();
        st.install_with_limit(b, Chunk::default(), limit, &centers)?;
        assert_eq!(st.is_resident(a), limit > 1);
        for _ in 0..5 {
            st.world.step().unwrap();
            st.reconcile_residency();
            st.wildlife.tick(st.world.tick_ms().into())?;
        }
        // 回到 a：小上限走重新挂载，大上限走留存唤醒。
        move_to(&mut st, a);
        if !st.is_resident(a) {
            let centers = st.active_centers();
            st.install_with_limit(a, Chunk::default(), limit, &centers)?;
        }
        for _ in 0..4 {
            st.world.step().unwrap();
            st.reconcile_residency();
            st.wildlife.tick(st.world.tick_ms().into())?;
        }
        Ok((st.world.now_ms(), st.wildlife.actor_ledger_for_test()))
    };
    let small = run(1)?;
    let huge = run(65_536)?;
    assert_eq!(small, huge);
    assert_eq!(small.1 .0.len(), 1);
    assert!(small.1 .1.is_empty());
    Ok(())
}
