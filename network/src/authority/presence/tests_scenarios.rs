//! 用 60 Hz `mw_player::Player` 在 `GridView` 上录制的联机移动场景验收与反例测试。
//!
//! 覆盖 70 / 120 / 200 / 300 ms 采样间隔、潜行矮缝（1.5 格体高）、穿墙/瞬移/飞升反例及拒绝计数。
use super::*;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use glam::Vec3;
use mw_player::testing::GridView;
use mw_player::{FrameInput, MoveInput, Player, PlayerConfig};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_wire::PathStep;
use mw_world::{BlockId, Chunk, ChunkPos, NameTable};
use std::sync::Arc;

const TICKET: [u8; 32] = [33; 32];
const ME: PlayerId = PlayerId(1);
const DT: f32 = 1.0 / 60.0;
const INTERVALS_MS: [u32; 4] = [70, 120, 200, 300];

struct Rig {
    st: AuthorityState,
    lease: u64,
    seq: u64,
    turn: u32,
}

fn rig_from_blocks(blocks: &[[i32; 3]], start: [f32; 3]) -> Result<Rig> {
    let mut chunks: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for &[x, y, z] in blocks {
        let p = mw_world::BlockPos::new(x, y, z);
        chunks
            .entry(p.chunk())
            .or_default()
            .set(p.local(), BlockId(1));
    }
    // 确保起止可能扫过的区块存在。
    for cx in -1..=1 {
        for cz in -1..=1 {
            chunks.entry(ChunkPos::new(cx, 0, cz)).or_default();
        }
    }
    let names = Arc::new(NameTable::from_names(
        ["base:air", "base:stone"].map(String::from).to_vec(),
    ));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks.clone()));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    for &cp in chunks.keys() {
        st.grants.grant(hash_ticket(&TICKET), ME, 1, cp)?;
    }
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    st.presence.0.get_mut(&ME).unwrap().pose.feet = start;
    Ok(Rig {
        st,
        lease: join.lease,
        seq: 0,
        turn: 0,
    })
}

impl Rig {
    fn wait(&mut self, ms: u64) {
        let end = self.st.world.now_ms() + ms;
        while self.st.world.now_ms() < end {
            self.st.step_world().unwrap();
        }
    }

    fn send_one(&mut self, pose: PlayerPose, age_ms: u32) -> Presence {
        self.seq += 1;
        let path = PlayerPath {
            lease: self.lease,
            turn: self.turn,
            unsettled: false,
            steps: vec![PathStep {
                sequence: self.seq,
                age_ms,
                pose,
            }],
        };
        self.st
            .follow_path(&TICKET, &DimScope::main(), &path)
            .unwrap()
    }
}

fn grid_from_blocks(blocks: &[[i32; 3]]) -> GridView {
    let mut grid = GridView {
        floor_y: -64,
        ..Default::default()
    };
    for &[x, y, z] in blocks {
        grid.block(x, y, z);
    }
    grid
}

/// 在 `GridView` 上以 60 Hz 推进 `Player`，返回每帧 `(elapsed_ms, feet, crouching)`。
fn record(
    blocks: &[[i32; 3]],
    start: Vec3,
    yaw: f32,
    frames: usize,
    mut control: impl FnMut(usize) -> MoveInput,
) -> Vec<(u32, [f32; 3], bool)> {
    let grid = grid_from_blocks(blocks);
    let mut player = Player::new(start, PlayerConfig::default());
    player.look.yaw = yaw;
    let mut out = Vec::with_capacity(frames + 1);
    out.push((
        0,
        player.body.pos.as_vec3().to_array(),
        player.body.crouching,
    ));
    for i in 1..=frames {
        let input = FrameInput {
            movement: control(i),
            ..Default::default()
        };
        let _ = player.update(&grid, &input, DT);
        let ms = (i as f32 * DT * 1000.0).round() as u32;
        out.push((
            ms,
            player.body.pos.as_vec3().to_array(),
            player.body.crouching,
        ));
    }
    out
}

fn flat(x0: i32, x1: i32, y: i32, z0: i32, z1: i32) -> Vec<[i32; 3]> {
    (x0..=x1)
        .flat_map(|x| (z0..=z1).flat_map(move |z| [[x, y, z]]))
        .collect()
}

fn check_sampled(name: &str, blocks: &[[i32; 3]], trace: &[(u32, [f32; 3], bool)]) {
    for gap_ms in INTERVALS_MS {
        let start = trace[0].1;
        let mut rig = rig_from_blocks(blocks, start).unwrap();
        rig.wait(500);
        let mut last_ms = trace[0].0;
        for &(ms, feet, crouching) in &trace[1..] {
            if ms.saturating_sub(last_ms) < gap_ms && ms != trace.last().unwrap().0 {
                continue;
            }
            let wait = u64::from(ms.saturating_sub(last_ms));
            rig.wait(wait);
            let pose = PlayerPose {
                feet,
                crouching,
                ..Default::default()
            };
            let reply = rig.send_one(pose, 0);
            assert_eq!(
                (reply.turn, reply.pose.feet),
                (0, feet),
                "{name} @ {gap_ms}ms failed at {ms}ms -> {feet:?}, rejects={:?}",
                rig.st.presence.reject_counts()
            );
            last_ms = ms;
        }
        assert_eq!(
            rig.st.presence.reject_counts().total(),
            0,
            "{name} @ {gap_ms}ms"
        );
    }
}

#[test]
fn player_60hz_scenarios_pass_at_all_sampling_intervals() {
    let fwd = |jump, sneak, sprint| MoveInput {
        forward: 1.0,
        jump,
        sneak,
        sprint,
        ..Default::default()
    };
    let yaw_pos_x = std::f32::consts::FRAC_PI_2;

    // 1. 按住前进跳上一格台阶。
    let mut blocks = flat(0, 10, 0, 0, 5);
    blocks.extend(flat(4, 10, 1, 0, 5));
    let trace = record(&blocks, Vec3::new(1.5, 1.0, 2.5), yaw_pos_x, 90, |i| {
        fwd((25..=35).contains(&i), false, false)
    });
    assert!(trace.iter().any(|p| p.1[0] > 4.5 && p.1[1] >= 2.0));
    check_sampled("jump_onto_step", &blocks, &trace);

    // 2. 走下 1 格边缘。
    let mut blocks = flat(0, 3, 1, 0, 5);
    blocks.extend(flat(0, 10, 0, 0, 5));
    let trace = record(&blocks, Vec3::new(1.5, 2.0, 2.5), yaw_pos_x, 90, |_| {
        fwd(false, false, false)
    });
    assert!(trace.last().unwrap().1[1] <= 1.01);
    check_sampled("walk_off_1_ledge", &blocks, &trace);

    // 3. 走下 2 格边缘。
    let mut blocks = flat(0, 3, 2, 0, 5);
    blocks.extend(flat(0, 10, 0, 0, 5));
    let trace = record(&blocks, Vec3::new(1.5, 3.0, 2.5), yaw_pos_x, 90, |_| {
        fwd(false, false, false)
    });
    assert!(trace.last().unwrap().1[1] <= 1.01);
    check_sampled("walk_off_2_ledge", &blocks, &trace);

    // 4. 潜行沿边缘走（确认不会掉下且服务端接受）。
    let blocks = flat(0, 4, 2, 0, 2);
    let trace = record(&blocks, Vec3::new(2.0, 3.0, 2.5), yaw_pos_x, 120, |_| {
        fwd(false, true, false)
    });
    assert!(trace.iter().all(|p| p.1[1] >= 2.99), "潜行护边不能坠落");
    check_sampled("sneak_along_edge", &blocks, &trace);

    // 5. 疾跑上楼梯。
    let mut blocks = flat(0, 10, 0, 0, 5);
    for step in 0..3 {
        blocks.extend(flat(3 + step, 10, 1 + step, 0, 5));
    }
    let trace = record(&blocks, Vec3::new(1.5, 1.0, 2.5), yaw_pos_x, 120, |i| {
        fwd(i % 28 == 10 || i % 28 == 11, false, true)
    });
    check_sampled("sprint_up_stairs", &blocks, &trace);

    // 6. 贴墙走。
    let mut blocks = flat(0, 10, 0, 0, 5);
    blocks.extend(flat(0, 10, 1, 3, 3));
    blocks.extend(flat(0, 10, 2, 3, 3));
    let trace = record(&blocks, Vec3::new(1.5, 1.0, 2.6), yaw_pos_x, 90, |_| {
        MoveInput {
            forward: 1.0,
            right: 0.4,
            ..Default::default()
        }
    });
    check_sampled("walk_along_wall", &blocks, &trace);

    // 7. 绕外墙角。
    let mut blocks = flat(0, 10, 0, 0, 8);
    blocks.extend(flat(4, 6, 1, 4, 6));
    blocks.extend(flat(4, 6, 2, 4, 6));
    let trace = record(&blocks, Vec3::new(2.5, 1.0, 3.6), yaw_pos_x, 120, |i| {
        if i < 65 {
            fwd(false, false, false)
        } else {
            MoveInput {
                right: 1.0,
                ..Default::default()
            }
        }
    });
    check_sampled("round_outer_corner", &blocks, &trace);
}

#[test]
fn crouch_low_gap_and_counter_examples_and_reject_counts() -> Result<()> {
    let mut blocks = flat(0, 10, 0, 0, 5);
    // 1.6 格矮缝：人站在 y=1.4，上方天花板底面在 y=3.0（潜行 1.5 可过，站立 1.8 被拒）。
    blocks.extend(flat(3, 6, 3, 0, 5));
    let mut rig = rig_from_blocks(&blocks, [1.5, 1.4, 2.5])?;
    rig.wait(500);
    let pose = |feet, crouching| PlayerPose {
        feet,
        crouching,
        ..Default::default()
    };
    let ok = rig.send_one(pose([4.5, 1.4, 2.5], true), 0);
    assert_eq!((ok.turn, ok.pose.feet), (0, [4.5, 1.4, 2.5]));
    let bad = rig.send_one(pose([4.5, 1.4, 2.5], false), 0);
    assert_eq!(bad.turn, 1);
    assert_eq!(rig.st.presence.reject_counts().collision, 1);

    let mut wall = flat(0, 14, 0, 0, 5);
    wall.extend((1..=4).flat_map(|y| (0..=5).map(move |z| [4, y, z])));
    let mut rig = rig_from_blocks(&wall, [2.5, 1.0, 2.5])?;
    rig.wait(500);
    assert_eq!(rig.send_one(pose([5.5, 1.0, 2.5], false), 0).turn, 1);
    assert_eq!(rig.st.presence.reject_counts().collision, 1);
    rig.turn = 1;
    rig.wait(500);
    assert_eq!(rig.send_one(pose([12.5, 1.0, 2.5], false), 0).turn, 2);
    assert_eq!(rig.st.presence.reject_counts().speed, 1);
    rig.turn = 2;
    rig.wait(500);
    assert_eq!(rig.send_one(pose([2.5, 10.0, 2.5], false), 0).turn, 3);
    assert_eq!(rig.st.presence.reject_counts().speed, 2);
    assert_eq!(rig.st.presence.reject_counts().total(), 3);
    Ok(())
}
