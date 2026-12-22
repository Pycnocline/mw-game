//! 抽屉柜：每格容量独立于物品堆叠上限的箱子（分片 logistics-drawers）。
//! 期望数量取自分片说明：单格 1×2048、双格 2×1024、四格 4×512，薄型柜容量减半。
use mw_play::{ChestStack, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn spot(g: &VoxelGame, dx: i32) -> BlockPos {
    let f = g.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + dx,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

fn stack(item: u32, n: u32) -> ChestStack {
    ChestStack::new(mw_items::ItemId(item), n)
}

#[test]
fn each_cabinet_slot_holds_far_more_than_a_stack() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    // (方块, 格数, 每格容量)
    let kinds = [
        ("base:drawer_1", 1usize, 2048u32),
        ("base:drawer_2", 2, 1024),
        ("base:drawer_4", 4, 512),
        ("base:drawer_slim_2", 2, 512),
        ("base:drawer_slim_4", 4, 256),
    ];
    for (i, (name, slots, cap)) in kinds.into_iter().enumerate() {
        let at = spot(&g, 2 + i as i32);
        g.set_block(at, g.registry().lookup(name).expect(name));
        let store = g.chest_at(at).expect(name);
        let mut c = store.write().unwrap();
        assert_eq!(c.slots().len(), slots, "{name}");
        // 一种物品只占一格：同种物品最多放满一格，多的退回；不同物品各占一格。
        for k in 0..slots as u32 {
            assert_eq!(
                c.give(stack(3 + k, cap + 100)),
                cap,
                "{name} 第 {k} 种物品占一格"
            );
            assert_eq!(c.count_of(3 + k), cap, "{name}");
        }
        assert_eq!(c.space_for(3), 0, "{name} 已满");
        assert_eq!(c.give(stack(3, 1)), 0, "{name} 同种不再开新格");
    }
}

#[test]
fn a_cabinet_keeps_its_capacity_across_a_save_and_spills_when_broken() {
    let d: PathBuf = std::env::temp_dir().join(format!("mw-play-drawer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let at = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let at = spot(&g, 2);
        g.set_block(at, g.registry().lookup("base:drawer_1").unwrap());
        assert_eq!(
            g.chest_at(at)
                .unwrap()
                .write()
                .unwrap()
                .give(stack(5, 1500)),
            1500
        );
        g.save().unwrap();
        at
    };
    let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    run(&mut g, 300);
    let store = g.chest_at(at).expect("重开后抽屉柜还在");
    assert_eq!(store.read().unwrap().count_of(5), 1500);
    // 读档后容量还是 2048：只能再放 548。
    assert_eq!(store.write().unwrap().give(stack(5, 1000)), 548);
    g.set_block(at, AIR);
    let out = g.frame(&FrameInput::default(), 0.016);
    let spilled: u32 = out.drops.iter().flat_map(|d| &d.items).map(|i| i.1).sum();
    assert_eq!(spilled, 2048, "拆掉抽屉柜，里面的东西全部掉出");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn depth_kits_add_one_base_capacity_each_up_to_three_and_survive_a_save() {
    let d: PathBuf = std::env::temp_dir().join(format!("mw-play-kit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (at, chest_at) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let (at, chest_at) = (spot(&g, 2), spot(&g, 4));
        g.set_block(at, g.registry().lookup("base:drawer_2").unwrap());
        g.set_block(chest_at, g.registry().lookup("base:chest").unwrap());
        assert!(!g.install_depth_kit(chest_at), "普通箱子装不了加深件");
        // 双格柜基础每格 1024：装 1、2、3 个后每格 2048、3072、4096，第 4 个装不上。
        for kits in 1..=3u32 {
            assert!(g.install_depth_kit(at), "第 {kits} 个");
        }
        assert!(!g.install_depth_kit(at), "最多 3 个");
        // 一种物品只占一格，所以同种物品最多放满一格 4096。
        assert_eq!(
            g.chest_at(at)
                .unwrap()
                .write()
                .unwrap()
                .give(stack(3, 9000)),
            4096
        );
        g.save().unwrap();
        (at, chest_at)
    };
    let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    run(&mut g, 300);
    let store = g.chest_at(at).unwrap();
    assert_eq!(
        store.read().unwrap().count_of(3),
        4096,
        "读档后内容与容量都还在"
    );
    assert_eq!(store.read().unwrap().slot_cap(), Some(4096));
    assert!(!g.install_depth_kit(at));
    assert!(g
        .chest_at(chest_at)
        .unwrap()
        .read()
        .unwrap()
        .slot_cap()
        .is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_conversion_drawer_keeps_one_total_for_ingots_and_blocks() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let at = spot(&g, 2);
    g.set_block(at, g.registry().lookup("base:drawer_convert").unwrap());
    let (ingot, block) = (
        g.items().id("iron_ingot").unwrap().0,
        g.items().id("iron_block").unwrap().0,
    );
    let store = g.chest_at(at).unwrap();
    let mut c = store.write().unwrap();
    // 手算：容量 2304 个锭（256 块）。先放 5 锭，再放 10 块折成 90 锭，共 95。
    assert_eq!(c.give(stack(ingot, 5)), 5);
    assert_eq!(c.give(stack(block, 10)), 10);
    assert_eq!((c.count_of(ingot), c.count_of(block)), (95, 0));
    // 按块取：95 / 9 = 10 整块，余 5 锭。
    assert_eq!(c.peek(&|i| i == block).map(|s| s.count), Some(10));
    let out = c.take(64, &|i| i == block).unwrap();
    assert_eq!((out.item.0, out.count), (block, 10));
    assert_eq!(c.count_of(ingot), 5);
    assert!(c.take(64, &|i| i == block).is_none(), "不足 9 锭出不了块");
    // 只收整块：剩余容量 2304 - 5 = 2299，够 255 块，多的退回。
    assert_eq!(c.give(stack(block, 300)), 255);
    assert_eq!(c.count_of(ingot), 5 + 255 * 9);
    drop(c);
    // 手动把块放进空柜：下一次访问时折回锭。
    c = store.write().unwrap();
    assert!(c.restore_slots(vec![Some(stack(block, 7))]));
    drop(c);
    let store = g.chest_at(at).unwrap();
    let c = store.read().unwrap();
    assert_eq!((c.count_of(ingot), c.count_of(block)), (63, 0));
}

#[test]
fn the_conversion_drawer_window_shows_and_gives_both_forms() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let at = spot(&g, 2);
    g.set_block(at, g.registry().lookup("base:drawer_convert").unwrap());
    let (ingot, block) = (
        g.items().id("iron_ingot").unwrap().0,
        g.items().id("iron_block").unwrap().0,
    );
    let store = g.chest_at(at).unwrap();
    let mut c = store.write().unwrap();
    assert_eq!(c.give(stack(ingot, 95)), 95);
    // 95 锭：小件格 95，大件格 10 整块。
    let view = c.window_slots();
    assert_eq!(view, [Some(stack(ingot, 95)), Some(stack(block, 10))]);
    // 窗口里拿走 4 块：95 - 36 = 59 锭。
    assert!(c
        .set_window_slots(&[view[0], Some(stack(block, 6))])
        .is_empty());
    assert_eq!(c.count_of(ingot), 59);
    // 再往大件格放到 8 块（加 2 块）：59 + 18 = 77 锭。
    let view = c.window_slots();
    assert!(c
        .set_window_slots(&[view[0], Some(stack(block, 8))])
        .is_empty());
    assert_eq!(c.count_of(ingot), 77);
}

#[test]
fn the_conversion_drawer_has_a_recipe() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let out = items.id("drawer_convert").unwrap();
    assert!(recipes.all().iter().any(|r| r.output.item == out));
}
