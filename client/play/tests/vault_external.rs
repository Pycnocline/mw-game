//! 外接口：旁边箱子里的东西在终端里看得到、取得出、存得进。
#![cfg(feature = "vault")]
use mw_items::ItemStack;
use mw_play::{disk_for, VoxelGame};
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

fn count(g: &mut VoxelGame, term: BlockPos) -> u64 {
    let lines = g.vault_entries(term, &Terminal::default()).unwrap();
    lines.iter().map(|e| e.count).sum()
}

#[test]
fn a_chest_beside_the_external_port_is_part_of_the_network() {
    let mut g = VoxelGame::open(None, 2026, cfg()).unwrap();
    run(&mut g, 300);
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32, dy: i32| base.offset([dx, dy, 0]);
    // 盘架里先不插盘：只靠外接的箱子也能用。
    for (p, name) in [
        (at(0, 0), "base:vault_rack"),
        (at(1, 0), "base:vault_line_light"),
        (at(2, 0), "base:vault_term"),
        (at(1, 1), "base:vault_port_ext"),
        (at(1, 2), "base:chest"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        assert!(g.set_block(p, b).is_some(), "{name}");
    }
    run(&mut g, 5);
    let (term, chest) = (at(2, 0), at(1, 2));
    let item = g.items().id("dirt").unwrap();
    let store = g.chest_at(chest).unwrap();
    store
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(item, 10)));
    run(&mut g, 2);
    assert_eq!(count(&mut g, term), 10);
    let held = |i: usize| store.read().unwrap().slots()[i].map_or(0, |s| s.count);

    assert_eq!(g.vault_take_item(term, item.0, 4), 4);
    assert_eq!((held(0), count(&mut g, term)), (6, 6));
    assert_eq!(g.vault_put_item(term, item.0, 3), 3);
    assert_eq!(count(&mut g, term), 9);

    // 插上盘后：存入先进盘，取出先拿盘里的。
    let rack = at(0, 0);
    g.vault()
        .unwrap()
        .racks()
        .insert(rack, 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    assert_eq!(g.vault_put_item(term, item.0, 5), 5);
    assert_eq!((held(0), count(&mut g, term)), (9, 14));
    assert_eq!(g.vault_take_item(term, item.0, 7), 7);
    assert_eq!((held(0), count(&mut g, term)), (7, 7));

    // 拆掉外接口，箱子里的不再算数，东西还在箱子里。
    let air = g.registry().lookup("base:air").unwrap();
    assert!(g.set_block(at(1, 1), air).is_some());
    run(&mut g, 5);
    assert_eq!((held(0), count(&mut g, term)), (7, 0));
}
