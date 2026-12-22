//! 单机警报器接信号线：没信号不出声，拉下拉杆后提示玩家，关掉后停。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg,
        Default::default(),
        Default::default(),
    )
    .unwrap()
}

fn place(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = g.registry().lookup(name).unwrap();
    g.set_block(at, id).unwrap();
}

/// 跑两秒，返回其中出现过的警报提示次数。
fn alarms(g: &mut VoxelGame) -> usize {
    let text = mw_play::i18n::tr("play.combat.siren");
    (0..20)
        .flat_map(|_| g.frame(&FrameInput::default(), 0.1).notices)
        .filter(|n| *n == text)
        .count()
}

#[test]
fn a_lever_turns_the_siren_on_and_off() {
    let mut g = open();
    alarms(&mut g);
    let feet = g.player().body.pos;
    let [x, y, z] = feet.to_array().map(|v| v.floor() as i32);
    let siren = BlockPos::new(x + 2, y, z);
    place(&mut g, siren, "base:alarm_siren");
    place(&mut g, siren.offset([1, 0, 0]), "base:signal_wire");
    place(&mut g, siren.offset([2, -1, 0]), "base:stone");
    place(&mut g, siren.offset([2, 0, 0]), "base:lever");
    assert_eq!(alarms(&mut g), 0);
    place(&mut g, siren.offset([2, 0, 0]), "base:lever_on");
    assert!(alarms(&mut g) >= 1);
    place(&mut g, siren.offset([2, 0, 0]), "base:lever");
    alarms(&mut g);
    assert_eq!(alarms(&mut g), 0);
}
