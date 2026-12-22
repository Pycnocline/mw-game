//! 蒸馏器与熬釜窗口（单机）：背包交料，成品进出货盘再取回背包。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, n: usize, dt: f32) {
    for _ in 0..n {
        game.frame(&Default::default(), dt);
    }
}

fn load(game: &mut VoxelGame, p: BlockPos) {
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.05);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    frames(game, 5, 0.05);
}

fn press(game: &mut VoxelGame, p: BlockPos, key: &str) {
    let page = game.site_page_at(p).expect("应有页面");
    let action = page.actions.iter().find(|a| a.key == key).unwrap().clone();
    game.site_press(p, &action).unwrap();
}

#[test]
fn herbs_go_in_and_extract_comes_back() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 939, cfg).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    load(&mut game, p);
    let block = game.registry().lookup("base:herb_distillery").unwrap();
    game.set_block(p, block);
    frames(&mut game, 5, 0.05);

    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let herb = items.id("herb_bundle").expect("药草束已登记");
    inv.inv.set(0, Some(ItemStack::new(herb, 2)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, p, "herb_bundle", 2).unwrap();
    press(&mut game, p, "water_100");
    press(&mut game, p, "power_on");
    press(&mut game, p, "start");
    frames(&mut game, 300, 0.1);
    let page = game.site_page_at(p).unwrap();
    let (item, n) = page
        .actions
        .iter()
        .find_map(|a| mw_play::parse_take(&a.key))
        .map(|(i, n)| (i.to_owned(), n))
        .expect("药草精应在出货盘");
    assert_eq!(item, "herb_extract");
    game.take_output(&mut s, p, &item, n).unwrap();
    let extract = s.items.id("herb_extract").unwrap();
    let held: u32 = (0..s.inv.inv.len())
        .filter_map(|i| s.inv.inv.get(i))
        .filter(|x| x.item == extract)
        .map(|x| x.count)
        .sum();
    assert_eq!(held, n);
}

#[test]
fn network_devices_show_their_state() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 940, cfg).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    load(&mut game, p);
    for (block, kind) in [
        ("base:essence_terminal", "essence_terminal"),
        ("base:essence_tank", "essence_tank"),
        ("base:essence_converter", "essence_port"),
        ("base:essence_auto_workbench", "essence_bench"),
    ] {
        let id = game.registry().lookup(block).unwrap();
        game.set_block(p, id);
        frames(&mut game, 5, 0.05);
        let page = game.site_page_at(p).expect(block);
        assert_eq!(page.kind, kind);
        assert!(!page.rows.is_empty());
        game.set_block(p, mw_world::AIR);
        frames(&mut game, 5, 0.05);
    }
}
