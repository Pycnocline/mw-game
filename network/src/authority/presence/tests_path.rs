//! 一次上报走多步：台阶和拐角照走，墙照挡，重发、乱序、旧校正号和虚报时间都占不到便宜。
use super::*;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_wire::PathStep;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;
use std::time::Duration;

const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);

struct Rig {
    st: AuthorityState,
    lease: u64,
    sequence: u64,
    turn: u32,
}

/// 一层石头地面，再加上 `extra` 里的方块。人站在 (1.5, 1, 1.5)。
fn rig(extra: &[[u8; 3]]) -> Result<Rig> {
    let mut chunk = Chunk::default();
    let floor = (0..16).flat_map(|x| (0..16).map(move |z| [x, 0, z]));
    for [x, y, z] in floor.chain(extra.iter().copied()) {
        chunk.set(LocalPos::new(x, y, z), BlockId(1));
    }
    let names = ["base:air", "base:stone"].map(String::from).to_vec();
    let names = Arc::new(NameTable::from_names(names));
    let origin = ChunkPos::new(0, 0, 0);
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*names).clone(),
        [(origin, chunk)].into(),
    ));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.grants.grant(hash_ticket(&TICKET), ME, 1, origin)?;
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    let mut rig = Rig {
        st,
        lease: join.lease,
        sequence: 0,
        turn: 0,
    };
    rig.st.presence.0.get_mut(&ME).unwrap().pose.feet = [1.5, 1., 1.5];
    Ok(rig)
}

impl Rig {
    fn wait(&mut self, ms: u64) {
        let end = self.st.world.now_ms() + ms;
        while self.st.world.now_ms() < end {
            self.st.step_world().unwrap();
        }
    }

    /// 每步隔 20 毫秒，最后一步刚走到。
    fn steps(&mut self, feet: &[[f32; 3]]) -> Vec<PathStep> {
        let left = feet.len() as u32;
        let steps = feet.iter().zip(1..).map(|(&feet, i)| PathStep {
            sequence: self.sequence + u64::from(i),
            age_ms: (left - i) * 20,
            pose: PlayerPose {
                feet,
                ..Default::default()
            },
        });
        let steps: Vec<_> = steps.collect();
        self.sequence += u64::from(left);
        steps
    }

    fn send(&mut self, steps: Vec<PathStep>, unsettled: bool) -> Presence {
        let path = PlayerPath {
            lease: self.lease,
            turn: self.turn,
            unsettled,
            steps,
        };
        self.st
            .follow_path(&TICKET, &DimScope::main(), &path)
            .unwrap()
    }
}

/// 从 (1.5, 1, 1.5) 跳上 (3, 1, 1) 的方块再从另一侧下来。
fn over_the_block() -> Vec<[f32; 3]> {
    let ground = |x| [x, 1., 1.5];
    let mut way = vec![ground(1.8), ground(2.1), ground(2.4), ground(2.6)];
    way.extend([1.3, 1.6, 1.9, 2.1].map(|y| [2.65, y, 1.5]));
    way.extend([2.9, 3.2, 3.5, 3.8, 4.1, 4.35].map(|x| [x, 2.05, 1.5]));
    way.extend([1.8, 1.5, 1.2, 1.].map(|y| [4.4, y, 1.5]));
    way
}

#[test]
fn a_jump_over_a_block_is_accepted_even_when_it_all_arrives_at_once() -> Result<()> {
    let mut rig = rig(&[[3, 1, 1]])?;
    let end = *over_the_block().last().unwrap();
    assert!(
        !clear(&rig.st, &TICKET, [1.5, 1., 1.5], [5.4, 1., 1.5]),
        "只看两头的话中间有方块"
    );
    rig.wait(1000);
    let steps = rig.steps(&over_the_block());
    let seen = rig.send(steps, false);
    assert_eq!((seen.turn, seen.sequence), (0, rig.sequence));
    assert_eq!(seen.pose.feet, end);
    Ok(())
}

#[test]
fn a_wall_stops_the_walk_at_the_last_good_step_and_old_paths_are_ignored() -> Result<()> {
    let wall: Vec<_> = (1..5)
        .flat_map(|y| (0..16).map(move |z| [4, y, z]))
        .collect();
    let mut rig = rig(&wall)?;
    rig.wait(1000);
    let through: Vec<_> = (1..=20).map(|i| [1.5 + 0.2 * i as f32, 1., 1.5]).collect();
    let steps = rig.steps(&through);
    let seen = rig.send(steps.clone(), false);
    assert_eq!(seen.turn, 1);
    assert!((3.4..=3.7).contains(&seen.pose.feet[0]), "{seen:?}");
    assert_eq!(seen.pose.feet, through[seen.sequence as usize - 1]);
    // 路上还有几份同样的，不会再改一次，也走不动。
    let settled = seen.pose;
    for _ in 0..3 {
        rig.wait(100);
        let again = rig.send(steps.clone(), false);
        assert_eq!((again.turn, again.pose), (1, settled));
    }
    // 换上新校正号从承认的地方往回走，马上接着算。
    rig.turn = 1;
    let back = rig.steps(&[settled.feet, [settled.feet[0] - 0.2, 1., 1.5]]);
    let seen = rig.send(back, false);
    assert_eq!((seen.turn, seen.sequence), (1, rig.sequence));
    Ok(())
}

#[test]
fn repeated_and_late_paths_do_not_move_anyone_back() -> Result<()> {
    let mut rig = rig(&[])?;
    rig.wait(1000);
    let steps = rig.steps(&[[1.7, 1., 1.5], [1.9, 1., 1.5], [2.1, 1., 1.5]]);
    // 前一份丢了，后一份照样带着全部步子。
    let seen = rig.send(steps.clone(), false);
    assert_eq!(seen.pose.feet[0], 2.1);
    let late = rig.send(steps[..1].to_vec(), false);
    assert_eq!((late.pose.feet[0], late.turn), (2.1, 0));
    Ok(())
}

#[test]
fn claiming_older_steps_buys_no_extra_distance() -> Result<()> {
    let mut rig = rig(&[])?;
    rig.wait(400);
    // 服务端只过了 0.4 秒，却说自己走了十秒、十二格。
    let far: Vec<_> = (1..=60).map(|i| [1.5 + 0.2 * i as f32, 1., 1.5]).collect();
    let mut steps = rig.steps(&far);
    for (i, step) in steps.iter_mut().enumerate() {
        step.age_ms = 10_000 - i as u32;
    }
    let seen = rig.send(steps, false);
    // 攒下的额度至多 0.35 秒，加上这 0.4 秒，按每秒 22 格算也到不了。
    let went = seen.pose.feet[0] - 1.5;
    assert!(seen.turn == 1 && went <= 22. * 0.75, "{went}");
    let more: Vec<_> = (1..=60).map(|i| [2., 1. + 0.2 * i as f32, 1.5]).collect();
    rig.turn = 1;
    let steps = rig.steps(&more);
    assert_eq!(rig.send(steps, false).turn, 2, "没过时间就没有新额度");
    Ok(())
}

#[test]
fn a_blocked_step_waits_while_an_edit_is_on_its_way() -> Result<()> {
    let wall: Vec<_> = (1..5).map(|y| [3, y, 1]).collect();
    let mut rig = rig(&wall)?;
    rig.wait(1000);
    let steps = rig.steps(&[[2.2, 1., 1.5], [3.2, 1., 1.5]]);
    let seen = rig.send(steps.clone(), true);
    assert_eq!((seen.turn, seen.sequence), (0, 1), "先不判错");
    rig.st.started -= Duration::from_millis(3100);
    rig.st.presence.0.get_mut(&ME).unwrap().last_ms += 3100;
    let seen = rig.send(steps, true);
    assert_eq!((seen.turn, seen.sequence), (1, 1), "等太久就判错");
    Ok(())
}

#[test]
fn a_teleport_discards_paths_already_on_the_way() -> Result<()> {
    let mut rig = rig(&[])?;
    rig.wait(1000);
    let first = rig.steps(&[[1.7, 1., 1.5]]);
    rig.send(first, false);
    assert!(rig.st.teleport_player(ME, &TICKET, [9.5, 1., 9.5]));
    rig.wait(500);
    let old = rig.steps(&[[1.9, 1., 1.5]]);
    let seen = rig.send(old, false);
    assert_eq!((seen.turn, seen.pose.feet), (1, [9.5, 1., 9.5]));
    Ok(())
}

#[test]
fn standing_still_keeps_the_player_online() -> Result<()> {
    let mut rig = rig(&[])?;
    let still = PlayerMove {
        lease: rig.lease,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [1.5, 1., 1.5],
            ..Default::default()
        }),
    };
    // 每次都是同一份上报，合起来远超过租约时长。
    for _ in 0..4 {
        rig.st.update_presence(&TICKET, &DimScope::main(), still)?;
        rig.st.started -= Duration::from_millis(LEASE_MS - 500);
    }
    rig.st.expire_players();
    assert!(rig.st.presence.has_lease(ME));
    Ok(())
}

#[test]
fn a_mount_keeps_up_when_the_line_stalls_and_the_boarding_order_comes_late() -> Result<()> {
    use mw_transport::{MOUNT_KIND, MOUNT_SEAT_UP};
    let mut r = rig(&[])?;
    let ship =
        r.st.wildlife
            .spawn_vehicle(MOUNT_KIND, [2_500, 1_000, 1_500], 0);
    let ship = ship.expect("生成坐骑");
    let ride = |from: u8, to: u8| -> Vec<[f32; 3]> {
        let x = (from..=to).map(|i| 2.5 + f32::from(i) * 0.15);
        x.map(|x| [x, 1. + MOUNT_SEAT_UP, 1.5]).collect()
    };
    let at = |r: &Rig| r.st.wildlife.vehicle(ship).map(|(_, p)| p.pos_mm[0]);
    // 人已经骑出去三格，“上去”才到。
    r.wait(1000);
    let steps = r.steps(&ride(0, 20));
    r.send(steps, false);
    assert_eq!(at(&r), Some(2_500));
    r.st.wildlife.set_rider(ME.0, Some(ship));
    let steps = r.steps(&ride(21, 21));
    r.wait(50);
    r.send(steps, false);
    assert_eq!(at(&r), Some(5_650));
    // 卡住一秒，攒下的步子一次到齐。
    r.wait(1000);
    let steps = r.steps(&ride(22, 60));
    r.send(steps, false);
    assert_eq!(at(&r), Some(11_500));
    // “下来”比最后几步先到：坐骑跟到停下的地方，人走开以后不再跟。
    r.st.wildlife.leave_vehicle(ME.0);
    r.wait(200);
    let mut last = ride(61, 66);
    last.push([13.8, 1., 1.5]);
    let steps = r.steps(&last);
    r.send(steps, false);
    assert_eq!(at(&r), Some(12_400));
    assert!(!r.st.wildlife.rides(ME.0));
    Ok(())
}
