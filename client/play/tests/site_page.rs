//! 基因实验室站点页（单机）：放下终端后有页面，按钮改变状态，拆除后页面消失，存读后仍在。
use mw_play::{SiteValue, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(game: &mut VoxelGame, p: BlockPos) {
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.05);
        if game.block(p).is_some() && game.stream_is_idle() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    for _ in 0..5 {
        game.frame(&Default::default(), 0.05);
    }
}

fn row(game: &VoxelGame, p: BlockPos, key: &str) -> Option<SiteValue> {
    let page = game.site_page_at(p)?;
    page.rows.into_iter().find(|r| r.0 == key).map(|r| r.1)
}

#[cfg(feature = "factory")]
#[test]
fn terminal_page_appears_persists_and_disappears() {
    let dir = std::env::temp_dir().join(format!("mw-site-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    assert!(game.site_page_at(p).is_none());
    let block = game.registry().lookup("base:gene_bank_t2").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    let page = game.site_page_at(p).expect("终端应有页面");
    assert_eq!(page.kind, "lab");
    // 新站点：实验台空闲，培养罐还没接种所以停机。
    assert_eq!(row(&game, p, "lab"), Some(SiteValue::Key("idle".into())));
    assert_eq!(row(&game, p, "vat"), Some(SiteValue::Key("stalled".into())));
    let on = page.actions.iter().find(|a| a.key == "power_on").unwrap();
    game.site_press(p, on).unwrap();
    game.save().unwrap();
    drop(game);
    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    run(&mut game, p);
    assert!(game.site_page_at(p).is_some(), "读档后站点仍在");
    game.set_block(p, AIR);
    run(&mut game, p);
    assert!(game.site_page_at(p).is_none());
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "factory")]
#[test]
fn farm_machines_have_pages_and_buttons_work() {
    let mut game = VoxelGame::open(None, 938, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:farm_manager_t2").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    let press = |game: &mut VoxelGame, key: &str| {
        let page = game.site_page_at(p).expect("应有页面");
        let action = page.actions.iter().find(|a| a.key == key).unwrap().clone();
        game.site_press(p, &action).unwrap();
        for _ in 0..3 {
            game.frame(&Default::default(), 0.05);
        }
    };
    press(&mut game, "add_crop");
    press(&mut game, "zone0");
    assert_eq!(
        row(&game, p, "farm_zone0"),
        Some(SiteValue::Key("crop_wheat".into()))
    );
    game.set_block(p, AIR);
    run(&mut game, p);
    let nursery = game.registry().lookup("base:nursery_t2").unwrap();
    game.set_block(p, nursery);
    run(&mut game, p);
    press(&mut game, "water");
    assert_eq!(
        row(&game, p, "farm_water"),
        Some(SiteValue::Text("4".into()))
    );
}

#[cfg(feature = "factory")]
#[test]
fn research_board_page_names_the_sample_it_wants() {
    let mut game = VoxelGame::open(None, 939, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:compute_rack").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    assert_eq!(game.site_page_at(p).unwrap().kind, "industry_research");
    assert_eq!(
        row(&game, p, "ir_next"),
        Some(SiteValue::Text("冲压工艺（控制板 T1）".into()))
    );
    assert_eq!(
        row(&game, p, "ir_job"),
        Some(SiteValue::Key("empty".into()))
    );
}

#[cfg(feature = "factory")]
#[test]
fn greenhouse_page_plants_the_chosen_crop() {
    let mut game = VoxelGame::open(None, 939, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:greenhouse_t3").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    for key in ["next_crop", "plant"] {
        let page = game.site_page_at(p).expect("应有页面");
        assert_eq!(page.kind, "greenhouse_t3");
        let action = page.actions.iter().find(|a| a.key == key).unwrap().clone();
        game.site_press(p, &action).unwrap();
        game.frame(&Default::default(), 0.05);
    }
    assert_eq!(
        row(&game, p, "farm_choice"),
        Some(SiteValue::Key("crop_rye".into()))
    );
    assert_eq!(
        row(&game, p, "farm_slots"),
        Some(SiteValue::Text("1 / 8".into()))
    );
    // 气候平移按钮：按一次温度加一档，到上限后不再给“调暖”。
    let press = |game: &mut VoxelGame, key: &str| {
        let page = game.site_page_at(p).unwrap();
        let action = page.actions.iter().find(|a| a.key == key).cloned().unwrap();
        game.site_press(p, &action).unwrap();
        run(game, p);
    };
    press(&mut game, "warmer");
    assert_eq!(
        row(&game, p, "farm_shift"),
        Some(SiteValue::Text("+1 / +0".into()))
    );
    let page = game.site_page_at(p).unwrap();
    assert!(!page.actions.iter().any(|a| a.key == "warmer"));
}

#[test]
fn greenhouse_produce_can_be_taken_into_the_bag() {
    use mw_items::PlayerInv;
    use mw_play::{Mode, Survival};
    let mut game = VoxelGame::open(None, 940, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:greenhouse_t3").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    for key in ["fertilize", "irrigate", "plant"] {
        let page = game.site_page_at(p).expect("应有页面");
        let action = page.actions.iter().find(|a| a.key == key).unwrap().clone();
        game.site_press(p, &action).unwrap();
        game.frame(&Default::default(), 0.05);
    }
    let taken = |game: &VoxelGame| {
        let page = game.site_page_at(p).expect("应有页面");
        page.actions
            .iter()
            .find_map(|a| mw_play::parse_take(&a.key).map(|(i, n)| (i.to_owned(), n)))
    };
    let mut got = None;
    for _ in 0..40_000 {
        game.frame(&Default::default(), 0.25);
        got = taken(&game);
        if got.is_some() {
            break;
        }
    }
    let (item, n) = got.expect("成熟后应能取出");
    assert_eq!(item, "produce_wheat");
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.take_output(&mut s, p, &item, n).unwrap();
    let id = items.id(&item).unwrap();
    let held: u32 = (0..s.inv.inv.len())
        .filter_map(|i| s.inv.inv.get(i))
        .filter(|x| x.item == id)
        .map(|x| x.count)
        .sum();
    assert_eq!(held, n);
    assert_eq!(taken(&game), None);
    // 种子往返：背包里存进种子库一粒，再取出一粒经出货盘拿回来。
    let seed = items.id("seed_wheat").unwrap();
    let count = |inv: &PlayerInv| -> u32 {
        (0..inv.inv.len())
            .filter_map(|i| inv.inv.get(i))
            .filter(|x| x.item == seed)
            .map(|x| x.count)
            .sum()
    };
    s.inv.inv.set(8, Some(mw_items::ItemStack::new(seed, 1)));
    game.put_input(&mut s, p, "seed_wheat", 1).unwrap();
    assert_eq!(count(s.inv), 0);
    let page = game.site_page_at(p).unwrap();
    let unbank = page.actions.iter().find(|a| a.key == "unbank").unwrap();
    game.site_press(p, unbank).unwrap();
    for _ in 0..5 {
        game.frame(&Default::default(), 0.25);
    }
    game.take_output(&mut s, p, "seed_wheat", 1).unwrap();
    assert_eq!(count(s.inv), 1);
}

#[cfg(feature = "factory")]
#[test]
fn a_hall_terminal_in_the_open_says_the_shell_is_not_closed() {
    let mut game = VoxelGame::open(None, 940, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:plant_terminal_wafer").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    let page = game.site_page_at(p).expect("终端应有页面");
    assert_eq!(page.kind, "plant");
    assert_eq!(
        row(&game, p, "plant_state"),
        Some(SiteValue::Key("plant_open".into()))
    );
    game.set_block(p, AIR);
    run(&mut game, p);
    assert!(game.site_page_at(p).is_none());
}

#[test]
fn every_farm_crop_produces_an_item_that_exists() {
    let (items, _) = mw_play::default_items().unwrap();
    let text = include_str!("../../../crates/mw-mod-farm/data/crops.json");
    let produce: Vec<&str> = text
        .split("\"produce\": \"base:")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(produce.len(), text.matches("\"produce\"").count());
    for name in produce {
        assert!(items.id(name).is_some(), "没有物品 {name}");
    }
}
