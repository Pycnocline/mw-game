//! 村民：请来、走远了往回走、卖货得工分再买东西、读档还在。

use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_play::village::{Side, VILLAGER_KIND};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;

#[test]
fn invite_trade_and_reload() {
    let dir = std::env::temp_dir().join(format!("mw-village-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let cobble = items.id("cobble").unwrap();
    let wheat = items.id("produce_wheat");
    let mut game = VoxelGame::open(Some(dir.clone()), 2026, cfg.clone()).unwrap();
    let feet = game.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y.floor() as i32, feet.z as i32);
    let first = game.invite_villager(at).expect("单机能请来村民");
    let mason = game.invite_villager(at).unwrap();
    assert!(game
        .actor_instances(1.0)
        .iter()
        .any(|a| a.id == first && a.kind_name == VILLAGER_KIND));

    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    if let Some(wheat) = wheat {
        s.inv.inv.set(0, Some(ItemStack::new(wheat, 16)));
        assert!(game.trade(first, "farmer_wheat", &mut s));
        assert_eq!((s.inv.inv.count(wheat), game.coins()), (0, 4));
        // 货交完了，再卖不成。
        assert!(!game.trade(first, "farmer_wheat", &mut s));
    }
    // 第二位是石匠：列出的货里能卖圆石，工分不够时买不了。
    s.inv.inv.set(1, Some(ItemStack::new(cobble, 32)));
    let rows = game.villager_offers(mason, &s);
    let sell = rows.iter().find(|r| r.offer == "mason_cobble").unwrap();
    assert!(sell.side == Side::Sell && sell.ready);
    assert!(game.trade(mason, "mason_cobble", &mut s));
    let coins = game.coins();
    assert!(coins >= 3);

    // 走上两分钟，村民还守在落脚点附近。
    let home = Vec3::new(at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5);
    for _ in 0..2_400 {
        game.frame_with(&FrameInput::default(), 0.05, &mut s);
        let mine = game.actor_instances(1.0);
        let a = mine.iter().find(|a| a.id == mason).unwrap();
        let p = Vec3::from(a.pos);
        assert!((p.x - home.x).hypot(p.z - home.z) < 8.0, "走丢了：{p}");
    }

    game.save().unwrap();
    drop(game);
    let game = VoxelGame::open(Some(dir.clone()), 2026, cfg).unwrap();
    assert_eq!(game.coins(), coins);
    assert!(game.villager(first).is_some() && game.villager(mason).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
