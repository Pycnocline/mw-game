//! 大环上的箱子、熔炉和工作台：站在环上放得下、打得开、熔炉照烧，存档重开还在，挖掉或拆环时东西不丢不多。
mod kit;
#[allow(dead_code)] // 场地工具只用到一部分。
mod ring_site;

use glam::Vec3;
use mw_items::ItemStack;
use mw_player::FrameInput;
use ring_site::{click, idle, Site};

#[test]
fn containers_on_the_ring_open_burn_save_and_give_back() {
    let dir = std::env::temp_dir().join(format!("mw-ring-cargo-{}", std::process::id()));
    let mut y = Site::new(&dir);
    let (cobble, plank) = (y.item("cobble"), y.item("plank"));

    let home = y.stand_on("chest");
    let at = y.run(&click(), 1).chest.expect("箱子窗口打开");
    assert!(y.game.window_block(at).is_some());
    y.fill(at, ItemStack::new(plank, 40));
    assert!(y.take(at, 15), "站在环上取得出来");
    assert_eq!(y.first(at), Some(ItemStack::new(plank, 25)));
    assert_eq!(y.held(plank), 15);

    // 存档重开，还站在箱子上，东西也在。
    let mut y = y.reopen(&dir);
    y.aim_at(home);
    assert_eq!(y.run(&click(), 1).chest, Some(at), "读档后还能打开");
    assert_eq!(y.first(at), Some(ItemStack::new(plank, 25)));

    // 挖掉箱子，里面的全到手，一件不多一件不少。
    y.dig(home);
    assert_eq!(y.held(plank), 40);
    assert!(y.game.chest_at(at).is_none());
    assert_eq!(y.held(y.item("chest")), 1);

    // 熔炉照烧。
    let down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..idle()
    };
    y.run(&down, 1);
    let home = y.stand_on("furnace");
    let fire = y.run(&click(), 1).furnace.expect("熔炉窗口打开");
    {
        let f = y.game.furnace_at(fire).unwrap();
        let mut f = f.write().unwrap();
        f.set_slot(0, Some(ItemStack::new(cobble, 3)), 64);
        f.set_slot(2, Some(ItemStack::new(plank, 10)), 64);
    }
    y.run(&idle(), 60 * 40);
    let made = y.game.furnace_at(fire).unwrap().read().unwrap().output;
    let made = made.unwrap();
    assert_eq!(made.count, 3);
    y.dig(home);
    assert_eq!(y.held(made.item), 3);

    y.run(&down, 1);
    y.stand_on("workbench");
    assert!(y.run(&click(), 1).bench, "工作台打得开");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn removing_the_ring_returns_what_its_chests_held() {
    let dir = std::env::temp_dir().join(format!("mw-ring-strays-{}", std::process::id()));
    let mut y = Site::new(&dir);
    let plank = y.item("plank");
    y.stand_on("chest");
    let at = y.run(&click(), 1).chest.expect("箱子窗口打开");
    y.fill(at, ItemStack::new(plank, 40));
    // 走远了够不着。
    y.game.teleport(Vec3::new(0.5, 300.0, 0.5));
    y.run(&idle(), 1);
    assert!(!y.take(at, 1));
    assert_eq!(y.game.clear_rings(), 1);
    y.run(&idle(), 3);
    assert_eq!(y.held(plank), 40);
    assert!(y.game.chest_at(at).is_none());
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}
