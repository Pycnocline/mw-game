//! 载具上的箱子、熔炉和工作台：内容跟着走，车上能开能取放，熔炉照烧，存档、停车、挖掉、断开、摔碎都不丢不多。
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{idle, Yard, BENCH, CHEST, CORE, FIRE, FLOOR};
use glam::Vec3;
use mw_items::ItemStack;
use mw_play::{Action, ContainerOp};
use mw_world::BlockPos;

fn take(at: BlockPos, count: u32) -> Action {
    Action::Container {
        pos: [at.x, at.y, at.z],
        op: ContainerOp {
            kind: 0,
            slot: 0,
            count,
        },
    }
}

#[test]
fn containers_ride_open_burn_save_and_come_back() {
    let dir = std::env::temp_dir().join(format!("mw-cargo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    y.build();
    let (cobble, plank) = (y.item("cobble"), y.item("plank"));
    let tool = ItemStack::new(y.item("wooden_pick"), 1);
    let tagged = y.game.shared_catalog().0;
    let tagged = tagged.with_entry(tool, "custom", Some(vec![7]));
    {
        let c = y.game.chest_at(CORE.offset(CHEST)).unwrap();
        let mut c = c.write().unwrap();
        c.set_slot(0, Some(ItemStack::new(plank, 40)));
        c.set_slot(5, Some(tagged));
        let f = y.game.furnace_at(CORE.offset(FIRE)).unwrap();
        let mut f = f.write().unwrap();
        f.set_slot(0, Some(ItemStack::new(cobble, 3)), 64);
        f.set_slot(2, Some(ItemStack::new(plank, 10)), 64);
    }
    y.run(&idle(), 2);
    let key = y.game.launch_vehicle(CORE).expect("带着箱子也能出发");
    y.run(&idle(), 60);
    assert!(y.game.loose_items().next().is_none(), "出发时没有掉东西");
    y.game.leave_vehicle();
    y.hover(key);

    // 打开箱子，取出 15 块木板。
    let at = y.use_cell(key, CHEST).chest.expect("箱子窗口打开");
    assert!(y.game.window_block(at).is_some());
    let slots = y.chest(at);
    assert_eq!(slots[0], Some(ItemStack::new(plank, 40)));
    assert_eq!(slots[5], Some(tagged), "附加数据还在");
    y.game.queue_action(take(at, 15));
    y.run(&idle(), 1);
    let results = y.game.take_action_results();
    assert!(results.iter().all(|r| r.outcome.is_ok()), "{results:?}");
    assert_eq!(y.chest(at)[0], Some(ItemStack::new(plank, 25)));
    assert_eq!(y.inv.inv.count(plank), 15);

    // 工作台和熔炉也能打开；熔炉在车上烧完了三块。
    assert!(y.use_cell(key, BENCH).bench);
    let fire = y.use_cell(key, FIRE).furnace.expect("熔炉窗口打开");
    y.run(&idle(), 60 * 40);
    let output = |y: &mut Yard, at| {
        let f = y.game.furnace_at(at).unwrap();
        let f = f.read().unwrap();
        (f.slot(0), f.output)
    };
    let (left, made) = output(&mut y, fire);
    assert_eq!((left, made.map(|s| s.count)), (None, Some(3)));

    // 离远了够不着。
    let near = y.game.player().body.pos;
    y.game.player_mut().teleport(near + glam::DVec3::Y * 12.0);
    y.run(&idle(), 1);
    y.game.queue_action(take(at, 1));
    y.run(&idle(), 1);
    assert!(y.game.take_action_results()[0].outcome.is_err());
    assert_eq!(y.chest(at)[0], Some(ItemStack::new(plank, 25)));

    // 存档再开，内容还在车上。
    y.game.save().unwrap();
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    y.run(&idle(), 30);
    y.hover(key);
    let again = y.use_cell(key, CHEST).chest.expect("读档后还能打开");
    assert_eq!(again, at);
    assert_eq!(y.chest(at)[0], Some(ItemStack::new(plank, 25)));
    assert!(y.chest(at)[5].is_some_and(|s| s.data.is_some()));

    // 停车，内容回到世界里的箱子和熔炉。
    let core = y.game.park_vehicle(key).unwrap();
    y.run(&idle(), 5);
    let home = core.offset(CHEST);
    assert_eq!(y.chest(home)[0], Some(ItemStack::new(plank, 25)));
    assert_eq!(output(&mut y, core.offset(FIRE)).1.unwrap().count, 3);
    assert!(y.game.chest_at(at).is_none(), "车上那份已经搬走");
    assert!(y.game.loose_items().next().is_none(), "停车时没有掉东西");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chest_dug_aboard_gives_everything_once() {
    let dir = std::env::temp_dir().join(format!("mw-cargo-dig-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    y.build();
    let plank = y.item("plank");
    let c = y.game.chest_at(CORE.offset(CHEST)).unwrap();
    c.write()
        .unwrap()
        .set_slot(3, Some(ItemStack::new(plank, 40)));
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 60);
    y.game.leave_vehicle();
    y.fly(false);
    y.run(&idle(), 60);
    assert_eq!(y.game.on_space().map(|s| s.0), Some(key), "站在甲板上");
    y.dig(key, CHEST);
    y.run(&idle(), 5);
    let loose = y.loose(plank);
    assert_eq!(y.inv.inv.count(plank) + loose, 40, "一件不多一件不少");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chest_cut_off_the_vehicle_keeps_its_contents() {
    let dir = std::env::temp_dir().join(format!("mw-cargo-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    y.build();
    for x in [3, 4] {
        y.set(CORE.offset([x, 0, 0]), "base:planks");
    }
    let far = CORE.offset([4, 1, 0]);
    y.set(far, "base:chest");
    let plank = y.item("plank");
    let c = y.game.chest_at(far).unwrap();
    c.write()
        .unwrap()
        .set_slot(3, Some(ItemStack::new(plank, 40)));
    drop(c);
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 60);
    y.game.leave_vehicle();
    y.fly(false);
    y.run(&idle(), 60);
    y.dig(key, [3, 0, 0]);
    y.run(&idle(), 600);
    assert_eq!(y.game.vehicles(), [key], "断下来的部分已经落地");
    let mut total = y.loose(plank) + y.inv.inv.count(plank) + y.stored(plank);
    // 挖掉的那块木板自己也算一件。
    total -= 1;
    assert_eq!(total, 40);
    assert_eq!(y.stored(plank), 40, "箱子完整地落在地上");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_crashed_chest_spills_exactly_what_it_held() {
    let dir = std::env::temp_dir().join(format!("mw-cargo-crash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    y.build();
    // 只有核心、发动机和一只箱子，从高处摔下来。
    let top = BlockPos::new(-10, FLOOR + 24, 0);
    let up = Vec3::new(0.5, FLOOR as f32 + 16.0, 0.5);
    y.game.player_mut().teleport(up);
    for _ in 0..300 {
        y.run(&idle(), 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    y.set(top, "base:vehicle_core");
    y.set(top.offset([0, -1, 0]), "base:chest");
    y.set(top.offset([0, 1, 0]), "base:vehicle_engine");
    let plank = y.item("plank");
    let c = y.game.chest_at(top.offset([0, -1, 0])).unwrap();
    c.write()
        .unwrap()
        .set_slot(3, Some(ItemStack::new(plank, 40)));
    drop(c);
    y.game.launch_vehicle(top).unwrap();
    y.game.leave_vehicle();
    y.game.player_mut().teleport(up);
    y.run(&idle(), 600);
    assert_eq!(y.loose(plank), 40, "撞碎的箱子把东西撒出来");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}
