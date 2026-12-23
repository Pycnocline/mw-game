//! 模拟距离集成测试：单机超距常驻/临时生物可见且静止、掉落物冻结且不丢失、
//! 强制加载并集生效与服务端上限收敛（时间切分确定性见 `network` 侧 `tests_sim`）。

#[allow(dead_code)]
mod common;
use common::cfg;
use mw_items::{ItemId, ItemStack};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_world::{BlockPos, ChunkPos};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

fn settled_game(radius_h: i32) -> VoxelGame {
    let mut c = cfg();
    c.radius_h = radius_h;
    let mut g = VoxelGame::new(7, c).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && (!g.player().body.on_ground || g.teleporting()) {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    g
}

fn chunk_of_f32(p: [f32; 3]) -> ChunkPos {
    BlockPos::new(
        p[0].floor() as i32,
        p[1].floor() as i32,
        p[2].floor() as i32,
    )
    .chunk()
}

#[test]
fn simulation_distance_defaults_clamps_and_respects_remote_cap() {
    let mut g = settled_game(12);
    assert_eq!(g.simulation_distance(), 8);
    g.set_simulation_distance(20);
    assert_eq!(g.simulation_distance(), 12);
    g.set_simulation_distance(2);
    assert_eq!(g.simulation_distance(), 4);
    g.set_simulation_distance(10);
    g.set_remote_sim_cap(Some(5));
    assert_eq!(g.simulation_distance(), 5);
    g.set_remote_sim_cap(None);
    assert_eq!(g.simulation_distance(), 10);
    g.set_view_distance(3, 3);
    assert_eq!(g.simulation_distance(), 3);
}

#[test]
fn outside_sim_actors_and_drops_stay_visible_and_frozen_then_resume_with_forced_chunk() {
    let mut g = settled_game(8);
    g.set_simulation_distance(4);
    let p = g.player().body.pos.as_vec3();
    // 在玩家模拟范围外（水平 6 个区块 = 96 格）放常驻/临时生物和两堆同格掉落物。
    let far_pos = [p.x + 96.0, p.y, p.z];
    let far_chunk = chunk_of_f32(far_pos);
    let far_mm = far_pos.map(|v| (v * 1_000.0) as i32);
    let perm_id = g.spawn_passive_actor(far_mm, Residency::Persistent);
    let eph_id = g.spawn_passive_actor(
        [far_mm[0], far_mm[1], far_mm[2] + 1_000],
        Residency::Ephemeral,
    );
    let near_id = g.spawn_passive_actor(
        [
            (p.x * 1_000.0) as i32,
            (p.y * 1_000.0) as i32,
            (p.z * 1_000.0) as i32,
        ],
        Residency::Persistent,
    );
    let perm_before = g.actor_record(perm_id).unwrap().pose;
    let eph_before = g.actor_record(eph_id).unwrap().pose;
    let near_before = g.actor_record(near_id).unwrap().pose;

    let drop_at = [far_pos[0], far_pos[1] + 4.0, far_pos[2]];
    let stack = ItemStack::new(ItemId(1), 1);
    g.drop_item(drop_at, stack, 64, 1.0);
    g.drop_item(drop_at, stack, 64, 1.0);
    assert_eq!(g.loose_items().count(), 2);

    // 推进 4 秒游戏时间：超距常驻与临时生物应仍可见且静止，超距掉落物不落不老不合并。
    for _ in 0..80 {
        g.frame(&FrameInput::default(), 0.05);
    }
    let vis_ids: BTreeSet<u64> = g.actor_instances(1.0).into_iter().map(|a| a.id).collect();
    assert!(vis_ids.contains(&perm_id), "超距常驻生物应保持可见");
    assert!(vis_ids.contains(&eph_id), "超距临时生物不得被删除");
    assert_eq!(g.actor_record(perm_id).unwrap().pose, perm_before);
    assert_eq!(g.actor_record(eph_id).unwrap().pose, eph_before);
    assert_ne!(
        g.actor_record(near_id).unwrap().pose,
        near_before,
        "范围内生物应推进"
    );

    let drops_frozen: Vec<_> = g.loose_items().copied().collect();
    assert_eq!(drops_frozen.len(), 2, "超距掉落物不得合并或消失");
    for d in &drops_frozen {
        assert_eq!(d.age, 0.0);
        assert_eq!(d.delay, 1.0);
        assert_eq!(d.pos[1], drop_at[1]);
    }

    // 叠加强制加载区块后，超距区块虽不在模拟半径内也应恢复推进。
    g.set_forced_sim_chunks(BTreeSet::from([far_chunk]));
    for _ in 0..80 {
        g.frame(&FrameInput::default(), 0.05);
    }
    let perm_after = g.actor_record(perm_id).unwrap().pose;
    let eph_after = g.actor_record(eph_id).unwrap().pose;
    assert!(
        perm_after != perm_before || eph_after != eph_before,
        "强制加载区块内生物应恢复推进"
    );
    let drops_after: Vec<_> = g.loose_items().copied().collect();
    assert!(
        drops_after.iter().all(|d| d.age > 0.0),
        "强制加载区块内掉落物应恢复推进"
    );
}
