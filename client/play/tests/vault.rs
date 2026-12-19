use mw_play::{disk_for, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_vault::media::Medium;
use mw_world::{BlockId, BlockPos, BlockRegistry};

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

fn id(game: &VoxelGame, name: &str) -> BlockId {
    game.registry().lookup(name).unwrap()
}

#[test]
fn disks_and_layout_survive_closing_and_reopening() {
    let d = std::env::temp_dir().join(format!("mw-play-vault-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (rack, term, disk_item) = {
        let mut g = VoxelGame::open(Some(d.clone()), 2026, cfg()).unwrap();
        run(&mut g, 300);
        let f = g.player().body.pos;
        let base = BlockPos::new(
            f.x.floor() as i32 + 3,
            f.y.floor() as i32 + 6,
            f.z.floor() as i32,
        );
        let at = |dx: i32, dy: i32| base.offset([dx, dy, 0]);
        let (rack, line, term) = (at(0, 0), at(1, 0), at(2, 0));
        for (p, name) in [
            (rack, "base:vault_rack"),
            (line, "base:vault_line_light"),
            (term, "base:vault_term"),
        ] {
            let b = id(&g, name);
            assert!(g.set_block(p, b).is_some(), "区块已加载：{name}");
        }
        run(&mut g, 5);
        assert!(g.vault().unwrap().verdict(term).is_some_and(|v| v.online()));
        let item = g.industry().unwrap().items().id("vault_disk_1").unwrap().0;
        let mut disk = disk_for("vault_disk_2").unwrap();
        disk.insert(item, 321);
        g.vault().unwrap().racks().insert(rack, 3, disk).unwrap();
        g.save().unwrap();
        (rack, term, item)
    };
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let disk = g
        .vault()
        .unwrap()
        .racks()
        .disk(rack, 3)
        .expect("盘还在盘架里");
    assert_eq!((disk.medium, disk.count(disk_item)), (Medium::Item, 321));
    assert!(
        g.vault().unwrap().verdict(term).is_some_and(|v| v.online()),
        "读档后重新联网"
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_terminal_stores_and_takes_through_the_racks() {
    use mw_vault::terminal::Terminal;
    let mut g = VoxelGame::open(None, 2026, cfg()).unwrap();
    run(&mut g, 300);
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32| base.offset([dx, 0, 0]);
    for (dx, name) in [
        (0, "base:vault_rack"),
        (1, "base:vault_line_light"),
        (2, "base:vault_term"),
    ] {
        let b = id(&g, name);
        g.set_block(at(dx), b).unwrap();
    }
    run(&mut g, 5);
    let (rack, term) = (at(0), at(2));
    let item = g.industry().unwrap().items().id("vault_disk_1").unwrap().0;
    let view = Terminal::default();
    assert!(
        matches!(g.vault_put(term, Medium::Item, item, 5), Some(Err(_))),
        "an empty rack takes nothing"
    );
    assert_eq!(g.vault_entries(term, &view).map(|e| e.len()), Some(0));
    g.vault()
        .unwrap()
        .racks()
        .insert(rack, 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    assert_eq!(g.vault_put(term, Medium::Item, item, 70), Some(Ok(70)));
    let e = g.vault_entries(term, &view).unwrap();
    assert_eq!((e.len(), e[0].count), (1, 70));
    assert_eq!(
        g.vault_take(term, Medium::Item, item, 100, 64),
        Some(Ok(64))
    );
    assert_eq!(
        g.vault()
            .unwrap()
            .racks()
            .disk(rack, 0)
            .unwrap()
            .count(item),
        6
    );
}
