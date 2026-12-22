//! 基因实验室从背包收耗材（单机）：接种、放蜂蜜，培养罐自行产出。
use mw_play::{SiteValue, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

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

/// 从背包放酶菌菌种和蜂蜜，培养罐自己产出提取液（水走管路）。
#[cfg(feature = "factory")]
#[test]
fn lab_takes_supplies_from_the_bag_and_the_vat_runs() {
    use mw_items::{ItemStack, PlayerInv};
    use mw_play::{Mode, Survival};
    let mut game = VoxelGame::open(None, 941, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:gene_bank_t2").unwrap();
    game.set_block(p, block);
    run(&mut game, p);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for (key, n) in [("strain_enzyme", 1), ("honey", 4)] {
        let stack = ItemStack::new(items.id(key).unwrap(), n);
        assert!(inv.give(&items, stack).is_none());
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    for (key, n) in [("strain_enzyme", 1), ("honey", 4)] {
        let page = game.site_page_at(p).expect("应有页面");
        let button = format!("put:{key}:{n}");
        assert!(
            page.actions.iter().any(|a| a.key == button),
            "缺按钮 {button}"
        );
        game.put_input(&mut s, p, key, n).unwrap();
        game.frame(&Default::default(), 0.05);
    }
    assert!((0..s.inv.inv.len()).all(|i| s.inv.inv.get(i).is_none()));
    let extracted = |game: &VoxelGame| matches!(row(game, p, "stock"), Some(SiteValue::Text(t)) if t.contains("fluid_extract"));
    for _ in 0..4000 {
        game.frame(&Default::default(), 0.25);
        if extracted(&game) {
            break;
        }
    }
    assert!(extracted(&game), "{:?}", row(&game, p, "stock"));
}

/// 蜂王放进实验室、取样一个位点、再原样取回背包。
#[cfg(feature = "factory")]
#[test]
fn lab_samples_a_queen_from_the_bag_and_returns_her() {
    use mw_items::{ItemStack, PlayerInv};
    use mw_play::{Mode, Survival};
    let mut game = VoxelGame::open(None, 942, cfg()).unwrap();
    let f = game.player().body.pos.floor().as_ivec3();
    let p = BlockPos::new(f.x + 2, f.y, f.z);
    run(&mut game, p);
    let block = game.registry().lookup("base:gene_bank_t2").unwrap();
    game.set_block(p, block);
    let apiary = BlockPos::new(p.x, p.y, p.z + 2);
    let wood = game.registry().lookup("base:apiary_wood").unwrap();
    game.set_block(apiary, wood);
    run(&mut game, p);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    // 蜂箱里育一代，得到一只真实的蜂王个体。
    let press = |game: &mut VoxelGame, key: &str| {
        let page = game.site_page_at(p).expect("应有页面");
        let action = page.actions.iter().find(|a| a.key == key).cloned();
        game.site_press(p, &action.expect(key)).unwrap();
        game.frame(&Default::default(), 0.05);
    };
    // 菌落越大每批用料越多（每 40 个活菌 2 份蜂蜜），所以多放几次。
    for (key, n) in [("strain_enzyme", 1)].into_iter().chain([("honey", 4); 8]) {
        let stack = ItemStack::new(items.id(key).unwrap(), n);
        assert!(inv.give(&items, stack).is_none());
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.put_input(&mut s, p, key, n).unwrap();
    }
    // 一次取样要 4 份提取液。
    let extract = |game: &VoxelGame| match row(game, p, "stock") {
        Some(SiteValue::Text(t)) => t
            .split("fluid_extract ×")
            .nth(1)
            .and_then(|n| n.split('，').next()?.parse::<u32>().ok())
            .unwrap_or(0),
        _ => 0,
    };
    for _ in 0..4000 {
        game.frame(&Default::default(), 0.25);
        if extract(&game) >= 4 {
            break;
        }
    }
    assert!(extract(&game) >= 4, "{:?}", row(&game, p, "stock"));
    game.site_command("base:apiary_sites", "queen", apiary, "field field")
        .unwrap();
    for _ in 0..1360 {
        game.frame(&Default::default(), 0.25);
    }
    // 页面按钮走的通道：蜂箱取出、实验室放入。
    let carry = |game: &mut VoxelGame, at: BlockPos, key: &str, inv: &mut PlayerInv| {
        let mut s = Survival {
            inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.move_specimen(&mut s, at, key).expect(key);
    };
    carry(&mut game, apiary, "specimen_take_queen", &mut inv);
    let queen = inv.inv.slots().iter().flatten().next().copied().unwrap();
    carry(&mut game, p, "specimen_queen", &mut inv);
    assert!(inv.inv.slots().iter().flatten().next().is_none());
    game.frame(&Default::default(), 0.05);
    assert_eq!(
        row(&game, p, "specimen"),
        Some(SiteValue::Key("queen".into()))
    );
    press(&mut game, "sample_work");
    for _ in 0..600 {
        game.frame(&Default::default(), 0.25);
    }
    assert!(
        matches!(row(&game, p, "bank"), Some(SiteValue::Text(t)) if t.starts_with("1 /")),
        "{:?}",
        row(&game, p, "bank")
    );
    carry(&mut game, p, "specimen_take", &mut inv);
    let back = (0..inv.inv.len())
        .filter_map(|i| inv.inv.get(i))
        .find(|s| s.item == queen.item)
        .expect("蜂王应回到背包");
    assert_eq!(back, queen);
}
