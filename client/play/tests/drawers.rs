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
        // 一种物品能放满它占的格：多余的放进别的空格（箱子规则），所以只塞一种时总量不超过格数乘容量。
        let put = c.give(stack(3, slots as u32 * cap + 100));
        assert_eq!(put, slots as u32 * cap, "{name} 总容量");
        assert_eq!(c.count_of(3), slots as u32 * cap, "{name}");
        assert_eq!(c.space_for(3), 0, "{name} 已满");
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
