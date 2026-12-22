//! 析谐炉（单机）：贴着线缆、发电机有燃料才析谐，拔掉线缆就停。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, SiteValue, Survival, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn frames(game: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        game.frame(&Default::default(), 0.1);
    }
}

fn state(game: &mut VoxelGame, p: BlockPos) -> String {
    let page = game.site_page_at(p).expect("应有页面");
    match page.rows.iter().find(|(k, _)| k == "furnace") {
        Some((_, SiteValue::Key(k))) => k.to_string(),
        other => panic!("没有状态行：{other:?}"),
    }
}

#[test]
fn runs_only_on_grid_power() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 941, cfg).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.05);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let cable = BlockPos::new(p.x, p.y, p.z + 1);
    let generator = BlockPos::new(p.x, p.y, p.z + 2);
    let block = game.registry().lookup("base:essence_furnace").unwrap();
    game.set_block(p, block);
    frames(&mut game, 5);

    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let coal = items.id("coal").unwrap();
    inv.inv.set(0, Some(ItemStack::new(coal, 8)));
    for (slot, (name, n)) in [("log", 3), ("iron_ingot", 3), ("quartz", 1), ("glass", 2)]
        .into_iter()
        .enumerate()
    {
        let id = items.id(name).unwrap();
        inv.inv.set(slot + 1, Some(ItemStack::new(id, n)));
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, p, "coal", 2).unwrap();
    frames(&mut game, 100);
    assert_eq!(state(&mut game, p), "no_power");

    for (pos, name) in [(cable, "base:cable"), (generator, "base:generator")] {
        let id = game.registry().lookup(name).unwrap();
        game.set_block(pos, id);
    }
    frames(&mut game, 5);
    assert_eq!(game.industry().unwrap().add_fuel(generator, "coal", 4), 4);
    frames(&mut game, 120);
    assert_eq!(state(&mut game, p), "idle");
    let page = game.site_page_at(p).unwrap();
    let tanks: Vec<_> = page
        .rows
        .iter()
        .filter(|(k, _)| k == "tank")
        .map(|(_, v)| format!("{v:?}"))
        .collect();
    assert!(tanks.iter().any(|t| t.contains("12")), "{tanks:?}");

    infuse(&mut game, &mut s, p);
}

fn press(game: &mut VoxelGame, p: BlockPos, key: &str) {
    let page = game.site_page_at(p).expect("应有页面");
    let action = page.actions.iter().find(|a| a.key == key).unwrap().clone();
    game.site_press(p, &action).unwrap();
}

/// 析谐炉贴着注谐台：炉里的谐质自动流过去，做出共振晶。
fn infuse(game: &mut VoxelGame, s: &mut Survival<'_>, furnace: BlockPos) {
    let table = BlockPos::new(furnace.x, furnace.y, furnace.z - 1);
    let id = game.registry().lookup("base:infusion_table_t1").unwrap();
    game.set_block(table, id);
    frames(game, 5);
    for item in ["quartz", "glass", "glass"] {
        game.put_input(s, table, item, 1).unwrap();
    }
    press(game, table, "infuse_resonance_crystal");
    for item in ["log", "iron_ingot"] {
        game.put_input(s, furnace, item, 3).unwrap();
        frames(game, 200);
    }
    let page = game.site_page_at(table).unwrap();
    let (item, n) = page
        .actions
        .iter()
        .find_map(|a| mw_play::parse_take(&a.key))
        .map(|(i, n)| (i.to_owned(), n))
        .expect("共振晶应在出货盘");
    assert_eq!((item.as_str(), n), ("resonance_crystal", 1));
    game.take_output(s, table, &item, n).unwrap();
}
