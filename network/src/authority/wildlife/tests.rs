//! 固定版本分页、撤权迟到帧和 A→B→A 到达次序。
use super::domain::run_actors;
use super::wire::{Query, LIMIT, PAGE};
use super::*;
use crate::authority::hash_ticket;
use crate::sync::{part_decode_reply, part_encode_request, PartPayload, PartRequest, PartStatus};
use mw_mod_actors::Op as ActorOp;
use mw_runtime::{ActorPose, MemoryStore};
use mw_session::PlayerId;
const A: ChunkPos = ChunkPos::new(0, 0, 0);
const B: ChunkPos = ChunkPos::new(-1, 0, 0);
const KEY: [u8; 32] = [7; 32];
const PLAYER: PlayerId = PlayerId(1);

fn pose(x: i32) -> ActorPose {
    ActorPose {
        pos_mm: [x, 2000, 500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}
fn fixture(n: usize) -> (Wildlife, AuthorityGrants, WildlifeClient) {
    fixture_with_limits(n, WildlifeLimits::default())
}
fn fixture_with_limits(
    n: usize,
    limits: WildlifeLimits,
) -> (Wildlife, AuthorityGrants, WildlifeClient) {
    let mut grants = AuthorityGrants::new();
    for pos in [A, B] {
        grants.grant(hash_ticket(&KEY), PLAYER, 1, pos).unwrap();
    }
    let mut host = Wildlife::open(
        &mut MemoryStore::default(),
        42,
        0,
        &grants.positions(),
        limits,
    )
    .unwrap();
    for _ in 0..n {
        let op = ActorOp::Spawn {
            kind: WANDERER.into(),
            pos_mm: pose(1500).pos_mm,
        };
        run_actors(&mut host.actors, op).unwrap();
    }
    let all: Vec<_> = host
        .actors
        .book()
        .active()
        .copied()
        .map(ActorDelta::Spawned)
        .collect();
    host.streams.publish(host.actors.book(), &all);
    (host, grants, WildlifeClient::default())
}
fn update(host: &mut Wildlife, x: i32) {
    let op = ActorOp::SetPose {
        id: 0,
        pose: pose(x),
    };
    assert_eq!(host.run_actor_op(op).len(), 1);
}

fn query(req: &PartRequest) -> Query {
    let raw = part_encode_request(&KEY, req.have_table, &req.items);
    Query {
        ticket: KEY,
        body: raw[36..].to_vec(),
        scope: None,
    }
}

fn environment(host: &mut Wildlife, grants: &AuthorityGrants) -> Vec<u8> {
    host.reply(
        grants,
        Query {
            ticket: KEY,
            body: Vec::new(),
            scope: None,
        },
    )
    .unwrap()
}

fn poll(
    host: &mut Wildlife,
    grants: &AuthorityGrants,
    client: &mut WildlifeClient,
    positions: &[ChunkPos],
) -> Vec<u8> {
    let q = client.query(positions).unwrap();
    let raw = host.reply(grants, query(&q)).unwrap();
    client.apply(&q, &raw).unwrap();
    client
        .apply_environment(&environment(host, grants))
        .unwrap();
    raw
}

#[test]
fn first_packet_and_request_bounds() {
    let (mut host, g, mut client) = fixture(0);
    let req = client.query(&[A]).unwrap();
    let encoded = part_encode_request(&KEY, req.have_table, &req.items);
    let mut expected = b"MWA2".to_vec();
    expected.extend(KEY);
    expected.extend([0, 0, 0, 0, 1, 0]);
    expected.extend([0; 48]);
    assert_eq!(encoded, expected);
    let mut bad = query(&req);
    bad.body.push(0);
    assert!(host.reply(&g, bad).is_err());
    assert!(client.query(&[A, A]).is_err());
    let all: Vec<_> = (0..=LIMIT).map(|x| ChunkPos::new(x as i32, 0, 0)).collect();
    assert!(client.query(&all[..LIMIT]).is_ok());
    assert!(client.query(&all).is_err());
    let raw = poll(&mut host, &g, &mut client, &[A]);
    assert_eq!(
        part_decode_reply(&raw, &[A]).unwrap().chunks[0].status,
        PartStatus::Complete
    );
}

#[test]
fn either_arrival_order_round_trip_and_no_late_resurrection() {
    for order in [[A, B], [B, A]] {
        let (mut host, g, mut c) = fixture(1);
        poll(&mut host, &g, &mut c, &[A, B]);
        for x in [-1, 555] {
            update(&mut host, x);
            // 分区的请求顺序固定，网络到达顺序可以相反。
            let packets = [A, B].map(|p| {
                let req = c.query(&[p]).unwrap();
                let raw = host.reply(&g, query(&req)).unwrap();
                (req, raw)
            });
            for p in order {
                let (req, raw) = &packets[usize::from(p == B)];
                c.apply(req, raw).unwrap();
            }
            let view = c.view().unwrap();
            assert_eq!(view.actors.len(), 1);
            assert_eq!(view.actors[0].pos_mm[0], x);
        }
        update(&mut host, 666);
        let late = c.query(&[A]).unwrap();
        let stale = host.reply(&g, query(&late)).unwrap();
        g.set_visible(PLAYER, A, false).unwrap();
        let denied = c.query(&[A]).unwrap();
        let raw = host.reply(&g, query(&denied)).unwrap();
        assert_eq!(c.apply(&denied, &raw).unwrap(), [A]);
        let mut bad_env = environment(&mut host, &g);
        bad_env.pop();
        assert!(c.apply_environment(&bad_env).is_err());
        assert!(c.view().unwrap().actors.is_empty());
        c.apply(&late, &stale).unwrap();
        assert!(c.view().unwrap().actors.is_empty());
        update(&mut host, 777);
        update(&mut host, 888);
        let epoch = g.set_visible(PLAYER, A, true).unwrap();
        // 重新授权后的代次即使被猜中，旧修订也不能补看撤权期间的移动。
        let mut forged = late.clone();
        forged.items[0].sub_epoch = epoch;
        let replacement = host.reply(&g, query(&forged)).unwrap();
        assert!(matches!(
            part_decode_reply(&replacement, &[A]).unwrap().chunks[0].payload,
            Some(PartPayload::Snapshot { .. })
        ));
        let fresh = c.query(&[A]).unwrap();
        let current = host.reply(&g, query(&fresh)).unwrap();
        assert!(matches!(
            part_decode_reply(&current, &[A]).unwrap().chunks[0].payload,
            Some(PartPayload::Snapshot { .. })
        ));
        c.apply(&fresh, &current).unwrap();
        let retry = host.reply(&g, query(&forged)).unwrap();
        assert!(matches!(
            part_decode_reply(&retry, &[A]).unwrap().chunks[0].payload,
            Some(PartPayload::Snapshot { .. })
        ));
        c.apply(&denied, &raw).unwrap();
        assert_eq!(c.view().unwrap().actors[0].pos_mm[0], 888);
        assert_eq!(host.run_actor_op(ActorOp::Despawn { id: 0 }).len(), 1);
        poll(&mut host, &g, &mut c, &[A]);
        assert!(c.view().unwrap().actors.is_empty());
    }
}

#[test]
fn fixed_page_while_moving_then_delta_revoke_and_restart() {
    let (mut host, g, mut c) = fixture(PAGE + 1);
    let first = poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(
        part_decode_reply(&first, &[A]).unwrap().chunks[0].status,
        PartStatus::Partial
    );
    assert!(c.view().unwrap().actors.is_empty());
    update(&mut host, 3500);
    poll(&mut host, &g, &mut c, &[A]);
    let snapshot = c.view().unwrap();
    assert_eq!(snapshot.actors.len(), PAGE + 1);
    assert_eq!(snapshot.actors[0].pos_mm[0], 1500);
    poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(c.view().unwrap().actors[0].pos_mm[0], 3500);
    c.forget(A);
    poll(&mut host, &g, &mut c, &[A]);
    let late = c.query(&[A]).unwrap();
    assert_eq!(late.items[0].offset, PAGE as u32);
    g.set_visible(PLAYER, A, false).unwrap();
    let denied = host.reply(&g, query(&late)).unwrap();
    assert_eq!(c.apply(&late, &denied).unwrap(), [A]);
    g.set_visible(PLAYER, A, true).unwrap();
    let denied = host.reply(&g, query(&late)).unwrap();
    assert_eq!(
        part_decode_reply(&denied, &[A]).unwrap().chunks[0].status,
        PartStatus::NoAccess
    );
    poll(&mut host, &g, &mut c, &[A]);
    host.unload(A);
    host.load(A);
    let q = c.query(&[A]).unwrap();
    let raw = host.reply(&g, query(&q)).unwrap();
    assert_eq!(
        part_decode_reply(&raw, &[A]).unwrap().chunks[0].payload,
        Some(PartPayload::Restart)
    );
    c.apply(&q, &raw).unwrap();
    assert!(c.view().unwrap().actors.is_empty());
    poll(&mut host, &g, &mut c, &[A]);
    poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(c.view().unwrap().actors.len(), PAGE + 1);
}

#[test]
fn malformed_later_part_cannot_change_earlier_chunk_or_environment() {
    let (mut host, g, mut c) = fixture(1);
    poll(&mut host, &g, &mut c, &[A, B]);
    let before = c.view().unwrap();
    update(&mut host, -1);
    host.tick(50).unwrap();
    let q = c.query(&[A, B]).unwrap();
    let mut raw = host.reply(&g, query(&q)).unwrap();
    raw.pop();
    assert!(c.apply(&q, &raw).is_err());
    assert_eq!(before, c.view().unwrap());
    let env = environment(&mut host, &g);
    let (_, sync) = mw_wire::open_environment(&env).unwrap();
    c.apply_environment(&env).unwrap();
    let after = c.view().unwrap();
    assert_eq!(after.env, sync.env);
    assert_eq!(after.env.sim_ms(), 50);
    assert_eq!(after.actors, before.actors);
}

#[test]
fn budget_exhaustion_returns_deferred_without_affecting_empty_chunks() {
    let limits = WildlifeLimits {
        snapshots: crate::sync::PartStoreConfig {
            per_player_bytes: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut host, g, mut c) = fixture_with_limits(PAGE + 1, limits);
    let raw = poll(&mut host, &g, &mut c, &[A, B]);
    let reply = part_decode_reply(&raw, &[A, B]).unwrap();
    assert_eq!(reply.chunks[0].status, PartStatus::Deferred);
    assert_eq!(reply.chunks[1].status, PartStatus::Complete);
    assert!(
        matches!(&reply.chunks[1].payload, Some(PartPayload::Snapshot { entities, .. }) if entities.is_empty())
    );
}

#[test]
fn forgotten_first_reply_cannot_restore_a_chunk_until_a_new_request() {
    let (mut host, g, mut c) = fixture(1);
    c.apply_environment(&environment(&mut host, &g)).unwrap();
    let first = c.query(&[A]).unwrap();
    let delayed = host.reply(&g, query(&first)).unwrap();
    c.retain(&Default::default());
    c.apply(&first, &delayed).unwrap();
    assert!(c.view().unwrap().actors.is_empty());
    poll(&mut host, &g, &mut c, &[A]);
    assert_eq!(c.view().unwrap().actors.len(), 1);
}
