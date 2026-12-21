//! 服务端战斗推进的测试：同样的输入下与共享宿主的参考运行逐字节一致，命中进入待消费队列。

use super::ground::flag_table;
use super::step::advance;
use super::*;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_combat::host::{
    Cell, Ground, MobHit as RefHit, Target, MOB_KINDS, MOB_SPEC, SPAWN_INTERVAL_MS,
};
use mw_runtime::{ActorPose, MemoryStore};
use mw_session::PlayerId;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeSet;

const SEED: i64 = 11;
const ME: PlayerId = PlayerId(7);
/// 夜里的天光扣减：整个天光被扣光，露天地表也是暗的。
const CEILING: i32 = 12;
const NIGHT: u8 = 15;

fn names() -> Vec<String> {
    ["base:air", "base:dirt"].map(String::from).into()
}

/// 3x3 个区块：y = 0 一层露天的泥土地面，暗是靠夜里的天光扣减。
fn terrain() -> TerrainSnapshot {
    let mut snap = TerrainSnapshot::default();
    for cx in -1..=1 {
        for cz in -1..=1 {
            let mut chunk = Chunk::default();
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(LocalPos::new(x, 0, z), BlockId(1));
                }
            }
            snap.chunks.insert(ChunkPos::new(cx, 0, cz), chunk);
        }
    }
    snap
}

/// 与上面世界一致的手写读数：参考运行不经服务端的任何转换。
struct Dark;

impl Ground for Dark {
    fn cell(&self, p: [i32; 3]) -> Option<Cell> {
        (p[0].abs() < 24 && p[2].abs() < 24 && (0..16).contains(&p[1])).then_some(Cell {
            solid: p[1] == 0,
            liquid: false,
        })
    }
    fn light(&self, _: [i32; 3]) -> u8 {
        0
    }
}

fn server(seed: i64) -> (CombatServer, Wildlife) {
    let wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        seed,
        0,
        &BTreeSet::from([ChunkPos::new(0, 0, 0)]),
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    let combat = CombatServer {
        host: CombatHost::new(seed as u64),
        last_ms: 0,
        hits: VecDeque::new(),
        flags: ground::flag_table(&names()).unwrap(),
        weather: WeatherRegistry::new(),
        passive: Default::default(),
        sites: super::sites::SiteScan::new(&names()),
        owners: Default::default(),
        told: Vec::new(),
    };
    (combat, wildlife)
}

/// 参考运行：只用共享宿主与一个手写的生物表，按单机包的顺序走每一刻。
fn reference(seed: u64, ticks: u64, step_ms: u64, me: [f32; 3]) -> (CombatHost, Vec<RefHit>) {
    let mut host = CombatHost::new(seed);
    // 新手保护期内敌怪不索敌；本测试考察追击，所以玩家一开始就出过手。
    host.player_struck(0, ME.0);
    let mut mobs: Vec<(u64, ActorPose)> = Vec::new();
    let mut next = 0;
    let mut hits = Vec::new();
    let mut last = 0;
    for t in 1..=ticks {
        let now = t * step_ms;
        let feet = me.map(f64::from);
        if let Some(plan) = host.plan_spawn(now, mobs.len(), feet, &Dark) {
            let [x, y, z] = plan.feet;
            mobs.push((
                next,
                ActorPose {
                    pos_mm: [x * 1_000 + 500, y * 1_000, z * 1_000 + 500],
                    vel_mm_s: [0; 3],
                    yaw_mdeg: 0,
                },
            ));
            host.finish_spawn(&plan, Some(next), now);
            next += 1;
        }
        host.sync_gone(now, &mobs.iter().map(|m| m.0).collect());
        let me_t = Target {
            key: ME.0,
            pos_mm: [(me[0] * 1_000.0) as i64, (me[2] * 1_000.0) as i64],
            eye_y_mm: ((me[1] + 1.62) * 1_000.0) as i64,
        };
        let out = host.step_ai(now, now - last, &mobs, &[me_t], &Dark);
        for (id, pose) in out.poses {
            mobs.iter_mut().find(|m| m.0 == id).unwrap().1 = pose;
        }
        for burst in &out.bursts {
            mobs.retain(|m| m.0 != burst.mob);
        }
        hits.extend(out.hits);
        last = now;
    }
    (host, hits)
}

#[test]
fn flag_table_marks_solid_and_opaque_by_name() {
    let flags = flag_table(&names()).unwrap();
    // 在露天的地面上盖一层顶棚（y = 12），验证遮挡与光照读数。
    let mut snap = terrain();
    for cx in -1..=1 {
        for cz in -1..=1 {
            let chunk = snap.chunks.get_mut(&ChunkPos::new(cx, 0, cz)).unwrap();
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(LocalPos::new(x, CEILING as u8, z), BlockId(1));
                }
            }
        }
    }
    let g = ground::ServerGround {
        terrain: &snap,
        flags: &flags,
        penalty: 0,
    };
    assert_eq!(
        g.cell([0, 0, 0]),
        Some(Cell {
            solid: true,
            liquid: false
        })
    );
    assert_eq!(g.cell([0, 1, 0]).map(|c| c.solid), Some(false));
    assert_eq!(g.cell([100, 1, 0]), None);
    // 顶棚在头顶：没有天光；拆掉顶棚的这一列是露天，天光 15 扣天气。
    assert_eq!(g.light([0, 1, 0]), 0);
    let mut open = snap.clone();
    open.chunks
        .get_mut(&ChunkPos::new(0, 0, 0))
        .unwrap()
        .set(LocalPos::new(0, CEILING as u8, 0), BlockId(0));
    let g = ground::ServerGround {
        terrain: &open,
        flags: &flags,
        penalty: 6,
    };
    assert_eq!(g.light([0, 1, 0]), 9);
}

#[test]
fn server_run_matches_the_shared_host_reference_byte_for_byte() {
    let (mut combat, mut wildlife) = server(SEED);
    combat.host.player_struck(0, ME.0);
    let snap = terrain();
    let me = [0.5, 1.0, 0.5];
    let ticks = 60;
    for t in 1..=ticks {
        advance(
            &mut combat,
            &mut wildlife,
            &snap,
            NIGHT,
            &[(ME, me)],
            t * 1000,
        );
    }
    let (reference, ref_hits) = reference(SEED as u64, ticks, 1000, me);
    assert_eq!(combat.host.save(), reference.save());
    assert!(
        reference.view().spawn_counter >= 5,
        "六十秒里应刷了好几次怪"
    );
    assert!(!ref_hits.is_empty(), "敌怪应追到玩家身边出手");
    // 命中队列与参考一致：同样的出手者、玩家与伤害，按发生顺序。
    let got: Vec<_> = combat
        .take_hits()
        .iter()
        .map(|h| (h.mob, h.player.0, h.damage))
        .collect();
    let want: Vec<_> = ref_hits
        .iter()
        .map(|h| (h.mob, h.player, h.damage))
        .collect();
    assert_eq!(got, want);
    assert!(combat.take_hits().is_empty(), "取走后队列清空");
}

#[test]
fn spawned_mobs_are_published_as_actors_of_the_hostile_kind() {
    let (mut combat, mut wildlife) = server(SEED);
    let snap = terrain();
    for t in 1..=5 {
        advance(
            &mut combat,
            &mut wildlife,
            &snap,
            NIGHT,
            &[(ME, [0.5, 1.0, 0.5])],
            t * 1000,
        );
    }
    assert_eq!(combat.host.view().spawn_counter, 1);
    let mobs = wildlife.active_of_any(&MOB_KINDS);
    assert_eq!(mobs.len(), 1);
    assert!(MOB_KINDS.iter().any(|k| wildlife.is_kind(mobs[0].0, k)));
    assert!(combat.host.view().enemies.contains_key(&mobs[0].0));
    // 间隔没到不再刷。
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        NIGHT,
        &[(ME, [0.5, 1.0, 0.5])],
        5_000 + SPAWN_INTERVAL_MS - 1,
    );
    assert_eq!(wildlife.active_of_any(&MOB_KINDS).len(), 1);
}

#[test]
fn nobody_online_means_no_spawning_and_gone_mobs_are_dropped() {
    let (mut combat, mut wildlife) = server(SEED);
    let snap = terrain();
    advance(&mut combat, &mut wildlife, &snap, NIGHT, &[], 10_000);
    assert!(wildlife.active_of_any(&MOB_KINDS).is_empty());
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        NIGHT,
        &[(ME, [0.5, 1.0, 0.5])],
        15_000,
    );
    let id = wildlife.active_of_any(&MOB_KINDS)[0].0;
    wildlife.despawn(id);
    advance(&mut combat, &mut wildlife, &snap, NIGHT, &[], 16_000);
    assert!(combat.host.view().enemies.is_empty());
    assert_eq!(combat.host.view().kills, 0);
}

#[test]
fn pending_hits_keep_only_the_newest() {
    let (mut combat, _) = server(SEED);
    for i in 0..(MAX_PENDING_HITS as u64 + 3) {
        combat.push_hit(MobHit {
            at_ms: i,
            mob: 1,
            player: ME,
            damage: 2,
        });
    }
    let hits = combat.take_hits();
    assert_eq!(hits.len(), MAX_PENDING_HITS);
    assert_eq!(hits[0].at_ms, 3);
}

#[test]
fn creative_players_are_never_chased_or_hit() {
    let (mut combat, mut wildlife) = server(SEED);
    let snap = terrain();
    combat.passive.insert(ME);
    for t in 1..=60 {
        advance(
            &mut combat,
            &mut wildlife,
            &snap,
            NIGHT,
            &[(ME, [0.5, 1.0, 0.5])],
            t * 1000,
        );
    }
    assert!(combat.host.view().spawn_counter >= 5, "照常在附近刷怪");
    assert!(combat.take_hits().is_empty(), "创造玩家不会被出手");
}
