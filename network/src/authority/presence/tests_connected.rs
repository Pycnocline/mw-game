//! 连接后的栅栏、畜栏围栏、管道、线缆与库网线缆在权威端移动核对时计入连接臂。
use super::*;
use crate::authority::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use crate::dimension::DimScope;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_wire::PathStep;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

const TICKET: [u8; 32] = [22; 32];
const ME: PlayerId = PlayerId(1);

const NAMES: [&str; 10] = [
    "base:air",
    "base:stone",
    "base:fence_wood",
    "base:pen_fence",
    "base:pipe",
    "base:cable",
    "base:vault_line_light",
    "base:vault_line_light_red",
    "base:vault_line_light_blue",
    "base:fence_gate_wood",
];

fn state_with(blocks: &[(u8, u8, u8, u32)]) -> Result<AuthorityState> {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    for &(x, y, z, id) in blocks {
        chunk.set(LocalPos::new(x, y, z), BlockId(id));
    }
    let names = Arc::new(NameTable::from_names(
        NAMES.into_iter().map(String::from).collect(),
    ));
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
    Ok(st)
}

#[test]
fn adjacent_fences_block_the_gap_but_allow_walking_beside_them() -> Result<()> {
    // 一排木栅栏（y=1, z=2, x=0..=5）。
    let row: Vec<_> = (0..=5).map(|x| (x, 1, 2, 2)).collect();
    let st = state_with(&row)?;
    assert!(
        !clear(&st, &TICKET, [2.0, 1.0, 0.5], [2.0, 1.0, 4.5]),
        "两根木栅栏之间的横杆应挡住通行"
    );
    assert!(
        !clear(&st, &TICKET, [2.5, 1.0, 0.5], [2.5, 1.0, 4.5]),
        "正对木栅栏柱子应挡住通行"
    );
    assert!(
        clear(&st, &TICKET, [0.5, 1.0, 0.8], [5.5, 1.0, 0.8]),
        "贴着栅栏旁边正常走不应被拒绝"
    );
    assert!(
        clear(&st, &TICKET, [2.0, 2.55, 0.5], [2.0, 2.55, 4.5]),
        "高于 1.5 格横杆后应放行"
    );
    // 栅栏连接后自身盒子高度仍按 48/32（1.5 格）抬高，与客户端 walk_boxes 一致。
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let view = motion::TerrainView(&terrain.chunks);
    let fence_boxes = st.block_table.walk_boxes(&view, BlockPos::new(1, 1, 2));
    assert!(fence_boxes.as_slice().iter().all(|b| b.max[1] == 48));
    // 单独一根木栅栏不伸臂，x=2.0 留出的缝隙仍能走过。
    let solo = state_with(&[(1, 1, 2, 2), (3, 1, 2, 2)])?;
    assert!(
        clear(&solo, &TICKET, [2.0, 1.0, 0.5], [2.0, 1.0, 4.5]),
        "不相邻的两根栅栏间没有横杆，应允许穿过"
    );
    Ok(())
}

#[test]
fn fence_connects_to_stone_and_gate_and_pen_fence_connects_too() -> Result<()> {
    // 石头在 (1,1,2)，木栅栏在 (2,1,2)：栅栏向石头伸出横杆。
    let stone_fence = state_with(&[(1, 1, 2, 1), (2, 1, 2, 2)])?;
    assert!(!clear(
        &stone_fence,
        &TICKET,
        [2.0, 1.0, 0.5],
        [2.0, 1.0, 4.5]
    ));
    // 栅栏门在 (1,1,2)，木栅栏在 (2,1,2)：栅栏向门伸出横杆。
    let gate_fence = state_with(&[(1, 1, 2, 9), (2, 1, 2, 2)])?;
    assert!(!clear(
        &gate_fence,
        &TICKET,
        [2.0, 1.0, 0.5],
        [2.0, 1.0, 4.5]
    ));
    // 相邻两根畜栏围栏。
    let pen_row = state_with(&[(1, 1, 2, 3), (2, 1, 2, 3)])?;
    assert!(!clear(&pen_row, &TICKET, [2.0, 1.0, 0.5], [2.0, 1.0, 4.5]));
    assert!(clear(&pen_row, &TICKET, [0.5, 1.0, 0.8], [3.5, 1.0, 0.8]));
    Ok(())
}

#[test]
fn connected_cables_pipes_and_vault_lines_match_link_rules() -> Result<()> {
    let boxes_at = |st: &AuthorityState, x: i32| {
        let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
        let view = motion::TerrainView(&terrain.chunks);
        st.block_table
            .walk_boxes(&view, BlockPos::new(x, 1, 2))
            .as_slice()
            .to_vec()
    };
    let solo_cable = boxes_at(&state_with(&[(1, 1, 2, 5)])?, 1);
    let solo_red = boxes_at(&state_with(&[(1, 1, 2, 7)])?, 1);
    let solo_pipe = boxes_at(&state_with(&[(1, 1, 2, 4)])?, 1);

    // 电缆相邻连接后多出横臂，挡住缝隙，旁边走放行。
    let cables = state_with(&[(1, 1, 2, 5), (2, 1, 2, 5)])?;
    assert!(boxes_at(&cables, 1).len() > solo_cable.len());
    assert!(!clear(&cables, &TICKET, [2.0, 1.0, 0.5], [2.0, 1.0, 4.5]));
    assert!(clear(&cables, &TICKET, [0.5, 1.0, 0.8], [3.5, 1.0, 0.8]));
    // 电缆与未染色库网线缆不属于同一组，互不伸臂。
    let mixed = state_with(&[(1, 1, 2, 5), (2, 1, 2, 6)])?;
    assert_eq!(boxes_at(&mixed, 1), solo_cable);
    // 两根管道连接后多出横臂，挡住缝隙，旁边走放行。
    let pipes = state_with(&[(1, 1, 2, 4), (2, 1, 2, 4)])?;
    assert!(boxes_at(&pipes, 1).len() > solo_pipe.len());
    assert!(!clear(&pipes, &TICKET, [2.0, 1.0, 0.5], [2.0, 1.0, 4.5]));
    assert!(clear(&pipes, &TICKET, [0.5, 1.0, 0.8], [3.5, 1.0, 0.8]));
    // 不同色库网线缆互不连接；未染色与红色相连后多出横臂并挡住缝隙。
    let diff_color = state_with(&[(1, 1, 2, 7), (2, 1, 2, 8)])?;
    assert_eq!(boxes_at(&diff_color, 1), solo_red);
    let plain_red = state_with(&[(1, 1, 2, 6), (2, 1, 2, 7)])?;
    assert!(boxes_at(&plain_red, 2).len() > solo_red.len());
    assert!(!clear(
        &plain_red,
        &TICKET,
        [2.0, 1.0, 0.5],
        [2.0, 1.0, 4.5]
    ));
    Ok(())
}

#[test]
fn follow_path_rejects_crossing_between_adjacent_fences() -> Result<()> {
    let mut st = state_with(&[(1, 1, 2, 2), (2, 1, 2, 2)])?;
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;
    st.presence.0.get_mut(&ME).unwrap().pose.feet = [2.0, 1.0, 1.2];
    let end = st.world.now_ms() + 1000;
    while st.world.now_ms() < end {
        st.step_world().unwrap();
    }
    let path = PlayerPath {
        lease: join.lease,
        turn: 0,
        unsettled: false,
        steps: vec![
            PathStep {
                sequence: 1,
                age_ms: 20,
                pose: PlayerPose {
                    feet: [2.4, 1.0, 1.2],
                    ..Default::default()
                },
            },
            PathStep {
                sequence: 2,
                age_ms: 0,
                pose: PlayerPose {
                    feet: [2.0, 1.0, 3.0],
                    ..Default::default()
                },
            },
        ],
    };
    let seen = st.follow_path(&TICKET, &DimScope::main(), &path)?;
    assert_eq!(seen.turn, 1, "穿过相邻栅栏横杆应被校正");
    assert_eq!(seen.sequence, 1, "贴着栅栏横移的一步应被接受");
    Ok(())
}
