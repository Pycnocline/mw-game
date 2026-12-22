//! 库存信号口：按库网里指定物品的存量点亮信号线那头的灯。
#![cfg(feature = "vault")]
use mw_play::{disk_for, PortUse, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.1);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn the_signal_port_follows_the_stock_of_the_chosen_item() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    run(&mut g, 300);
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32, dy: i32| base.offset([dx, dy, 0]);
    let id = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    for (p, name) in [
        (at(0, 0), "base:vault_rack"),
        (at(1, 0), "base:vault_line_light"),
        (at(2, 0), "base:vault_line_light"),
        (at(3, 0), "base:vault_term"),
        (at(2, 1), "base:vault_port_signal"),
        (at(3, 1), "base:signal_wire"),
        (at(4, 1), "base:signal_lamp"),
    ] {
        let b = id(&g, name);
        assert!(g.set_block(p, b).is_some(), "{name}");
    }
    run(&mut g, 5);
    g.vault()
        .unwrap()
        .racks()
        .insert(at(0, 0), 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    let item = g.items().id("dirt").unwrap();
    let port = at(2, 1);
    let lit = |g: &mut VoxelGame| {
        let lamp = g.block(at(4, 1)).unwrap();
        g.registry().def(lamp).unwrap().name == "base:signal_lamp_on"
    };
    let used = g
        .vault()
        .unwrap()
        .use_port(port, "base:vault_port_signal", Some(item));
    assert_eq!(used, PortUse::Signal(Some((item, 64, 0))));
    run(&mut g, 20);
    assert!(!lit(&mut g), "没货不亮");

    let term = at(3, 0);
    assert_eq!(g.vault_put_item(term, item.0, 32), 32);
    run(&mut g, 20);
    assert!(lit(&mut g));
    let watch = g.vault().unwrap().signal_watch(port);
    assert_eq!(watch, Some((item, 64, 7)));

    assert_eq!(g.vault_take_item(term, item.0, 32), 32);
    run(&mut g, 20);
    assert!(!lit(&mut g), "取空了熄灭");

    assert_eq!(g.vault_put_item(term, item.0, 1), 1);
    run(&mut g, 20);
    assert!(lit(&mut g));
    let air = id(&g, "base:air");
    g.set_block(port, air);
    run(&mut g, 20);
    assert!(!lit(&mut g), "口拆掉了熄灭");
}
