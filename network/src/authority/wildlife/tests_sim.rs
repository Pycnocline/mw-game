//! 联机生物模拟距离冻结、可见性保留、强制加载并集与时间切分确定性测试。

use super::*;
use mw_runtime::MemoryStore;
use mw_session::PlayerId;
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;
use std::collections::BTreeSet;

fn setup() -> (Wildlife, AuthorityGrants, ChunkPos, ChunkPos) {
    let near = ChunkPos::new(0, 0, 0);
    let far = ChunkPos::new(6, 0, 0);
    let loaded = BTreeSet::from([near, far]);
    let mut store = MemoryStore::default();
    let mut w = Wildlife::open(&mut store, 42, 0, &loaded, Default::default()).unwrap();
    let mut g = AuthorityGrants::new();
    let ticket = [7u8; 32];
    for c in [near, far] {
        g.grant(super::super::hash_ticket(&ticket), PlayerId(1), 1, c)
            .unwrap();
    }
    w.spawn_with(WANDERER, [104_000, 0, 8_000], Residency::Persistent)
        .unwrap();
    w.spawn_with(WANDERER, [104_000, 0, 9_000], Residency::Ephemeral)
        .unwrap();
    w.spawn_with(WANDERER, [8_000, 0, 8_000], Residency::Persistent)
        .unwrap();
    (w, g, near, far)
}

#[test]
fn server_actors_outside_sim_stay_visible_and_stationary_then_resume_and_forced_runs() {
    let (mut w, g, near, far) = setup();
    let ticket = [7u8; 32];
    let mut client = WildlifeClient::default();
    let sync_view = |w: &mut Wildlife, c: &mut WildlifeClient| {
        let env_bytes = w
            .reply(
                &g,
                Query {
                    ticket,
                    body: Vec::new(),
                    scope: None,
                },
            )
            .unwrap();
        c.apply_environment(&env_bytes).unwrap();
        for pos in [near, far] {
            let req = c.query(&[pos]).unwrap();
            let raw = crate::sync::part_encode_request(&ticket, req.have_table, &req.items);
            let bytes = w
                .reply(
                    &g,
                    Query {
                        ticket,
                        body: raw[36..].to_vec(),
                        scope: None,
                    },
                )
                .unwrap();
            c.apply(&req, &bytes).unwrap();
        }
    };
    sync_view(&mut w, &mut client);
    let before = client.view().unwrap();
    assert_eq!(before.actors.len(), 3, "常驻、临时超距与近处生物均应可见");

    let sim = SimRange::new(vec![near], 2, BTreeSet::new());
    for _ in 0..100 {
        w.tick_in(50, Some(&sim)).unwrap();
    }
    sync_view(&mut w, &mut client);
    let frozen = client.view().unwrap();
    assert_eq!(frozen.actors.len(), 3, "超距常驻与临时生物均不得移除");
    let far_before: Vec<_> = before
        .actors
        .iter()
        .filter(|a| a.pos_mm[0] >= 90_000)
        .collect();
    let far_after: Vec<_> = frozen
        .actors
        .iter()
        .filter(|a| a.pos_mm[0] >= 90_000)
        .collect();
    assert_eq!(far_after, far_before, "超距生物位姿必须保持不变");
    let near_before = before.actors.iter().find(|a| a.pos_mm[0] < 90_000).unwrap();
    let near_after = frozen.actors.iter().find(|a| a.pos_mm[0] < 90_000).unwrap();
    assert_ne!(near_after.pos_mm, near_before.pos_mm, "近处生物应正常游走");

    // 强制加载区块并集：即使玩家仍在 near、sim_radius=2，加入 far 后超距生物照常推进。
    let forced = SimRange::new(vec![near], 2, BTreeSet::from([far]));
    for _ in 0..100 {
        w.tick_in(50, Some(&forced)).unwrap();
    }
    sync_view(&mut w, &mut client);
    let resumed = client.view().unwrap();
    let far_resumed: Vec<_> = resumed
        .actors
        .iter()
        .filter(|a| a.pos_mm[0] >= 90_000)
        .collect();
    assert_eq!(far_resumed.len(), 2, "强制加载区块内常驻与临时生物应仍可见");
    assert!(
        far_resumed
            .iter()
            .zip(far_before.iter())
            .any(|(a, b)| a.pos_mm != b.pos_mm),
        "强制加载区块内生物应恢复推进"
    );
}

#[test]
fn wildlife_sim_range_step_splits_are_deterministic() {
    let near = ChunkPos::new(0, 0, 0);
    let far = ChunkPos::new(6, 0, 0);
    let ticket = [7u8; 32];
    let sim = SimRange::new(vec![near], 2, BTreeSet::new());
    let run = |step_ms: u64, steps: usize| -> Vec<(u64, [i32; 3], i32)> {
        let (mut w, g, _, _) = setup();
        for _ in 0..steps {
            w.tick_in(step_ms, Some(&sim)).unwrap();
        }
        let mut client = WildlifeClient::default();
        let env_bytes = w
            .reply(
                &g,
                Query {
                    ticket,
                    body: Vec::new(),
                    scope: None,
                },
            )
            .unwrap();
        client.apply_environment(&env_bytes).unwrap();
        for pos in [near, far] {
            let req = client.query(&[pos]).unwrap();
            let raw = crate::sync::part_encode_request(&ticket, req.have_table, &req.items);
            let bytes = w
                .reply(
                    &g,
                    Query {
                        ticket,
                        body: raw[36..].to_vec(),
                        scope: None,
                    },
                )
                .unwrap();
            client.apply(&req, &bytes).unwrap();
        }
        let mut out: Vec<_> = client
            .view()
            .unwrap()
            .actors
            .into_iter()
            .map(|a| (a.id, a.pos_mm, a.yaw_mdeg))
            .collect();
        out.sort();
        out
    };
    let hz20 = run(50, 100);
    let hz50 = run(20, 250);
    let one_shot = run(5000, 1);
    assert_eq!(hz20, hz50, "20 Hz 与 50 Hz 切分下生物位姿必须一致");
    assert_eq!(hz20, one_shot, "单步与分步推进下生物位姿必须一致");
}
