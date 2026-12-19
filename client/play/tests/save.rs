use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
#[cfg(feature = "factory")]
use mw_world::BlockRegistry;
use mw_world::{BlockId, BlockPos};
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn run(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn edits_and_position_survive_closing_and_reopening() {
    let d = dir("reopen");
    let (spot, feet, new) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let feet = g.player().body.pos;
        let spot = BlockPos::new(
            feet.x.floor() as i32 + 1,
            feet.y.floor() as i32 - 2,
            feet.z.floor() as i32,
        );
        let old = g.block(spot).expect("脚边区块已加载");
        let new = if old == BlockId(1) {
            BlockId(2)
        } else {
            BlockId(1)
        };
        assert!(g.set_block(spot, new).is_some());
        g.save().unwrap();
        (spot, feet, new)
    };
    assert!(d.join("world.txt").exists());
    let mut g = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    assert!(
        (g.player().body.pos - feet).length() < 1e-3,
        "回到存档时的位置"
    );
    run(&mut g, 300);
    assert_eq!(g.block(spot), Some(new), "改动还在");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn without_a_save_directory_nothing_is_written() {
    let mut g = VoxelGame::new(2026, cfg()).unwrap();
    run(&mut g, 5);
    assert!(g.save().is_ok());
}

#[cfg(feature = "factory")]
#[test]
fn machine_stock_and_generator_fuel_survive_closing_and_reopening() {
    let d = dir("machines");
    let item = |g: &mut VoxelGame, key: &str| g.items().id(key).expect(key).0;
    let (press, gen, stone) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let feet = g.player().body.pos;
        let base = BlockPos::new(
            feet.x.floor() as i32 + 1,
            feet.y.floor() as i32,
            feet.z.floor() as i32,
        );
        let (press, gen) = (base, BlockPos::new(base.x + 2, base.y, base.z));
        let block = |g: &VoxelGame, n: &str| g.registry().lookup(n).expect(n);
        let (pb, gb) = (block(&g, "base:press"), block(&g, "base:generator"));
        g.set_block(press, pb);
        g.set_block(gen, gb);
        run(&mut g, 5);
        let stone = item(&mut g, "stone");
        assert!(
            g.industry()
                .unwrap()
                .with_machine(press, |m| m.input.insert(stone, 7))
                .unwrap()
                > 0
        );
        assert!(g.industry().unwrap().add_fuel(gen, "coal", 3) > 0);
        g.save().unwrap();
        (press, gen, stone)
    };
    let ro = mw_save::DirStore::open_readonly(&d, &mw_world::Registry::new()).unwrap();
    assert!(ro.domain_file_name("machines").is_some());
    assert!(ro.domain_file_name("power-blocks").is_some());
    drop(ro);
    let mut g = VoxelGame::open(Some(d.clone()), 999, cfg()).unwrap();
    run(&mut g, 300);
    let kept = g
        .industry()
        .unwrap()
        .with_machine(press, |m| m.input.count(stone));
    assert_eq!(kept, Some(7), "压机里的库存还在");
    assert!(g.industry().unwrap().is_machine(press));
    // 发电机的燃料：再塞满一罐，罐里已有的部分会让这次收下的更少。
    let first = g.industry().unwrap().add_fuel(gen, "coal", 1_000_000);
    let fresh = {
        let d2 = dir("machines-fresh");
        let mut f = VoxelGame::open(Some(d2.clone()), 2026, cfg()).unwrap();
        run(&mut f, 300);
        let gb = f.registry().lookup("base:generator").unwrap();
        f.set_block(gen, gb);
        run(&mut f, 5);
        let n = f.industry().unwrap().add_fuel(gen, "coal", 1_000_000);
        let _ = std::fs::remove_dir_all(d2);
        n
    };
    assert!(first < fresh, "存档里的燃料占着罐子：{first} < {fresh}");
    let _ = std::fs::remove_dir_all(d);
}
