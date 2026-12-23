//! 小型发生器（单机）：从贴着的箱子取料，经线缆给析谐炉供电；两台同种挨着各减半，隔开才叠加。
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

fn row(game: &mut VoxelGame, p: BlockPos, key: &str) -> Option<String> {
    let page = game.site_page_at(p).expect("应有页面");
    page.rows
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| match v {
            SiteValue::Key(k) => k.to_string(),
            SiteValue::Text(t) | SiteValue::Item(t) | SiteValue::Fluid(t) => t.clone(),
        })
}

fn place(game: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = game.registry().lookup(name).expect(name);
    game.set_block(at, id);
}

/// 放一只装着 32 份采石粉的箱子。
fn fuel_chest(game: &mut VoxelGame, at: BlockPos) {
    place(game, at, "base:chest");
    frames(game, 5);
    let (items, _) = mw_play::default_items().unwrap();
    let powder = items.id("stone_powder").unwrap();
    game.chest_at(at)
        .expect("箱子")
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(powder, 32)));
}

#[test]
fn a_chest_fed_burner_powers_the_furnace() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 945, cfg).unwrap();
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
    let burner = BlockPos::new(p.x, p.y, p.z + 2);
    let chest = BlockPos::new(p.x, p.y, p.z + 3);
    place(&mut game, p, "base:essence_furnace");
    place(&mut game, cable, "base:cable");
    place(&mut game, burner, "base:ash_burner");
    fuel_chest(&mut game, chest);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv
        .set(0, Some(ItemStack::new(items.id("log").unwrap(), 3)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, p, "log", 3).unwrap();
    frames(&mut game, 100);
    // 一台灰渣炉每秒 8，析谐炉要 10：带不动。
    assert_eq!(row(&mut game, p, "furnace").as_deref(), Some("no_power"));
    assert_eq!(row(&mut game, burner, "gen_output").as_deref(), Some("8"));
    let held = game.chest_at(chest).unwrap().read().unwrap().slots()[0];
    assert!(held.map_or(0, |s| s.count) < 32, "燃料应从箱子取走");

    // 3 格内再放一台同种：两台各减半，合计仍是 8。
    let near = BlockPos::new(p.x + 2, p.y, p.z + 2);
    for x in 1..=4 {
        place(
            &mut game,
            BlockPos::new(p.x + x, p.y, p.z + 1),
            "base:cable",
        );
    }
    place(&mut game, near, "base:ash_burner");
    fuel_chest(&mut game, BlockPos::new(near.x, near.y, near.z + 1));
    frames(&mut game, 100);
    assert_eq!(row(&mut game, p, "furnace").as_deref(), Some("no_power"));

    // 挪到 4 格外：各 8，合计 16，析得动。
    place(&mut game, near, "base:air");
    let far = BlockPos::new(p.x + 4, p.y, p.z + 2);
    place(&mut game, far, "base:ash_burner");
    frames(&mut game, 5);
    fuel_chest(&mut game, BlockPos::new(far.x, far.y, far.z + 1));
    frames(&mut game, 300);
    assert_eq!(row(&mut game, p, "furnace").as_deref(), Some("idle"));
}
