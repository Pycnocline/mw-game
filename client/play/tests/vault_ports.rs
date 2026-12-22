//! 导入口和导出口：箱子里的货进库网，指定的货送出去。
#![cfg(feature = "vault")]
use mw_items::ItemStack;
use mw_play::{disk_for, PortUse, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_vault::terminal::Terminal;
use mw_world::{BlockPos, BlockRegistry};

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
fn ports_move_goods_between_chests_and_the_network() {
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
        (at(1, 2), "base:chest"),
        (at(2, 2), "base:chest"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        assert!(g.set_block(p, b).is_some(), "{name}");
    }
    run(&mut g, 5);
    let (term, inbox, outbox) = (at(3, 0), at(1, 2), at(2, 2));
    g.vault()
        .unwrap()
        .racks()
        .insert(at(0, 0), 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    let item = g.items().id("dirt").unwrap();
    let source = g.chest_at(inbox).unwrap();
    source
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(item, 10)));
    run(&mut g, 30);
    assert!(source.read().unwrap().slots().iter().all(Option::is_none));
    let count = |g: &mut VoxelGame| {
        let lines = g.vault_entries(term, &Terminal::default()).unwrap();
        lines.iter().map(|e| e.count).sum::<u64>()
    };
    assert_eq!(count(&mut g), 10);

    let target = g.chest_at(outbox).unwrap();
    run(&mut g, 30);
    assert!(
        target.read().unwrap().slots().iter().all(Option::is_none),
        "没指定就不送"
    );
    let out = at(2, 1);
    let set = g
        .vault()
        .unwrap()
        .use_port(out, "base:vault_port_out", Some(item));
    assert_eq!(set, PortUse::Set(item));
    run(&mut g, 60);
    let sent: u32 = target
        .read()
        .unwrap()
        .slots()
        .iter()
        .flatten()
        .map(|s| s.count)
        .sum();
    assert_eq!(sent, 10);
    assert_eq!(count(&mut g), 0);
    assert!(g.vault().unwrap().racks().disk(at(0, 0), 0).is_some());
}
