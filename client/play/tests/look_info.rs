use glam::IVec3;
use mw_play::VoxelGame;
use mw_player::{FrameInput, Hit};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn hit_at(p: BlockPos) -> Option<Hit> {
    Some(Hit {
        cell: IVec3::new(p.x, p.y, p.z),
        normal: IVec3::Y,
        distance: 2.0,
    })
}

#[test]
fn looking_at_blocks_and_machines_gives_name_mining_time_and_state() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let f = g.player().body.pos;
    let at = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    assert!(g.look_info(None, false).is_none());

    let press = g.registry().lookup("base:press").unwrap();
    g.set_block(at, press);
    run(&mut g, 5);
    let info = g.look_info(hit_at(at), false).expect("机器有信息");
    assert_eq!(info.lines[0], "冲压机");
    assert!(info.lines[1].starts_with("挖掘") || info.lines[1] == "瞬间破坏");
    assert!(info.lines[2].starts_with("空闲"), "{:?}", info.lines);
    assert_eq!(info.lines.len(), 3);

    let stone = g.registry().lookup("base:stone").unwrap();
    let rock = BlockPos::new(at.x, at.y, at.z + 3);
    g.set_block(rock, stone);
    let info = g.look_info(hit_at(rock), true).unwrap();
    assert_eq!(info.lines.len(), 2, "普通方块只有名称和挖掘时间");
}
