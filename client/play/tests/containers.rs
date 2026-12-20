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

/// 脚边一个空格（站稳后头顶上方）。
fn spot(g: &VoxelGame) -> BlockPos {
    let f = g.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

#[test]
fn a_chest_holds_items_and_spills_them_when_broken() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let at = spot(&g);
    assert!(g.chest_at(at).is_none(), "空地不是箱子");
    let chest = g.registry().lookup("base:chest").expect("箱子方块已登记");
    g.set_block(at, chest);
    let store = g.chest_at(at).expect("箱子方块有存储");
    assert_eq!(
        store
            .write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(3), 40)),
        40
    );
    let same = g.chest_at(at).unwrap();
    assert_eq!(same.read().unwrap().total(), 40, "拿到的是同一份存储");

    g.set_block(at, AIR);
    let out = g.frame(&FrameInput::default(), 0.016);
    let spilled: u32 = out.drops.iter().flat_map(|d| &d.items).map(|i| i.1).sum();
    assert_eq!(spilled, 40, "拆掉箱子，里面的东西全部掉出");
    assert!(g.chest_at(at).is_none());
}

#[test]
fn chest_contents_survive_closing_and_reopening() {
    let d: PathBuf = std::env::temp_dir().join(format!("mw-play-chest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let at = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let at = spot(&g);
        g.set_block(at, g.registry().lookup("base:chest").unwrap());
        let store = g.chest_at(at).unwrap();
        store
            .write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(5), 12));
        store
            .write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(9), 3));
        g.save().unwrap();
        at
    };
    let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
    run(&mut g, 300);
    let store = g.chest_at(at).expect("重开后箱子还在");
    let c = store.read().unwrap();
    assert_eq!((c.count_of(5), c.count_of(9)), (12, 3));
    drop(c);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn bigger_chests_have_more_slots_and_keep_them_across_a_save() {
    let d: PathBuf = std::env::temp_dir().join(format!("mw-play-bigchest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let sizes = [
        ("base:chest", 27),
        #[cfg(feature = "factory")]
        ("base:chest_copper", 36),
        #[cfg(feature = "factory")]
        ("base:chest_iron", 54),
    ];
    let spots = |g: &VoxelGame| {
        let at = spot(g);
        [0, 2, 4].map(|dx| BlockPos::new(at.x, at.y, at.z + dx))
    };
    let at = {
        let mut g = VoxelGame::open(Some(d.clone()), 2027, cfg()).unwrap();
        run(&mut g, 300);
        let at = spots(&g);
        for ((name, n), p) in sizes.iter().zip(at) {
            g.set_block(
                p,
                g.registry()
                    .lookup(name)
                    .unwrap_or_else(|| panic!("{name}")),
            );
            let store = g.chest_at(p).unwrap();
            assert_eq!(store.read().unwrap().slots().len(), *n, "{name}");
            store
                .write()
                .unwrap()
                .give(ChestStack::new(mw_items::ItemId(4), 7));
        }
        g.save().unwrap();
        at
    };
    let mut g = VoxelGame::open(Some(d.clone()), 2027, cfg()).unwrap();
    run(&mut g, 300);
    for ((name, n), p) in sizes.iter().zip(at) {
        let store = g.chest_at(p).unwrap_or_else(|| panic!("{name} 重开后还在"));
        assert_eq!(store.read().unwrap().slots().len(), *n, "{name}");
        assert_eq!(store.read().unwrap().count_of(4), 7);
    }
    let _ = std::fs::remove_dir_all(&d);
}
