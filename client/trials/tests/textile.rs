//! 织物装备场景进场后：缝纫台放布缝出外套；富集台从析谐炉取刚出矿晶。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn cloth_becomes_a_jacket_and_ore_becomes_a_cluster() {
    let dir = std::env::temp_dir().join(format!("mw-trial-textile-{}", std::process::id()));
    mw_trials::build("textile", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let sewing = BlockPos::new(3, FLAT_SURFACE as i32 + 1, -4);
    let enrich = BlockPos::new(0, sewing.y, sewing.z);
    mw_showcase::ctx::goto(&mut game, sewing).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for (slot, name) in ["cloth", "iron_ore"].iter().enumerate() {
        let id = items.id(name).unwrap();
        inv.inv.set(slot, Some(ItemStack::new(id, 8)));
    }
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.put_input(&mut s, sewing, "cloth", 8).unwrap();
    game.site_command("base:sewing_site", "sew", sewing, "jacket")
        .unwrap();
    game.put_input(&mut s, enrich, "iron_ore", 1).unwrap();
    let ready = |game: &VoxelGame, at, item: &str| {
        let page = game.site_page_at(at).expect("站点页");
        page.actions
            .iter()
            .any(|a| mw_play::parse_take(&a.key).is_some_and(|t| t.0 == item))
    };
    for _ in 0..120 {
        mw_showcase::ctx::settle(&mut game, 5);
        if ready(&game, sewing, "work_jacket_t1") && ready(&game, enrich, "ore_cluster_iron") {
            break;
        }
    }
    let rows = |at| format!("{:?}", game.site_page_at(at).map(|p| (p.rows, p.actions)));
    assert!(ready(&game, sewing, "work_jacket_t1"), "{}", rows(sewing));
    assert!(ready(&game, enrich, "ore_cluster_iron"), "{}", rows(enrich));
    game.take_output(&mut s, sewing, "work_jacket_t1", 1)
        .unwrap();
    let jacket = items.id("work_jacket_t1").unwrap();
    assert_eq!(inv.inv.count(jacket), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
