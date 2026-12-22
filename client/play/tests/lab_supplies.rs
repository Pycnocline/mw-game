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
