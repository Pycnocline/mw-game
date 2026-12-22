//! 导入口和导出口的液体部分：储罐里的液体进库网，指定的液体送回储罐。
#![cfg(all(feature = "vault", feature = "factory"))]
use mw_play::{disk_for, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_vault::terminal::Terminal;
use mw_world::{BlockPos, BlockRegistry};

/// 储罐里用的液体编号。
const FLUID: u32 = 0;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.1);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn ports_move_fluid_between_tanks_and_the_network() {
    let mut g = VoxelGame::open(None, 2026, cfg()).unwrap();
    run(&mut g, 300);
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32, dy: i32| base.offset([dx, dy, 0]);
    for (p, name) in [
        (at(0, 0), "base:vault_rack"),
        (at(1, 0), "base:vault_line_light"),
        (at(2, 0), "base:vault_line_light"),
        (at(3, 0), "base:vault_term"),
        (at(1, 1), "base:vault_port_in"),
        (at(2, 1), "base:vault_port_out"),
        (at(1, 2), "base:tank"),
        (at(2, 2), "base:tank"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        assert!(g.set_block(p, b).is_some(), "{name}");
    }
    run(&mut g, 5);
    let (term, inbox, outbox) = (at(3, 0), at(1, 2), at(2, 2));
    g.vault()
        .unwrap()
        .racks()
        .insert(at(0, 0), 0, disk_for("vault_disk_fluid_1").unwrap())
        .unwrap();
    let source = g.tank_at(inbox).unwrap();
    source.write().unwrap().fill(FLUID, 3_000).unwrap();
    run(&mut g, 40);
    assert_eq!(source.read().unwrap().contents(), None);
    let count = |g: &mut VoxelGame| {
        let lines = g.vault_entries(term, &Terminal::default()).unwrap();
        lines.iter().map(|e| (e.key, e.count)).collect::<Vec<_>>()
    };
    assert_eq!(count(&mut g), vec![(FLUID, 3_000)]);

    let target = g.tank_at(outbox).unwrap();
    run(&mut g, 30);
    assert_eq!(target.read().unwrap().contents(), None, "没指定就不送");
    assert_eq!(g.cycle_port_fluid(at(2, 1)), Some(Some(FLUID)));
    run(&mut g, 40);
    assert_eq!(target.read().unwrap().contents(), Some((FLUID, 3_000)));
    assert!(count(&mut g).is_empty());
    // 网络里没有液体了，再换一次就是不送。
    assert_eq!(g.cycle_port_fluid(at(2, 1)), Some(None));
}
