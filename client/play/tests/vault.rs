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
        assert!(g.vault().verdict(term).is_some_and(|v| v.online()));
        let item = g.industry().items().id("vault_disk_1").unwrap().0;
        let mut disk = disk_for("vault_disk_2").unwrap();
        disk.insert(item, 321);
        g.vault().racks().insert(rack, 3, disk).unwrap();
        g.save().unwrap();
        (rack, term, item)
    };
    let mut g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let disk = g.vault().racks().disk(rack, 3).expect("盘还在盘架里");
    assert_eq!((disk.medium, disk.count(disk_item)), (Medium::Item, 321));
    assert!(
        g.vault().verdict(term).is_some_and(|v| v.online()),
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
    let item = g.industry().items().id("vault_disk_1").unwrap().0;
    let view = Terminal::default();
    assert!(
        matches!(g.vault_put(term, Medium::Item, item, 5), Some(Err(_))),
        "an empty rack takes nothing"
    );
    assert_eq!(g.vault_entries(term, &view).map(|e| e.len()), Some(0));
    g.vault()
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
    assert_eq!(g.vault().racks().disk(rack, 0).unwrap().count(item), 6);
}

mod disks {
    use mw_items::{builtin, PlayerInv};
    use mw_play::{disk_stack, stack_disk, Mode, Survival, VoxelGame};
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_vault::media::Medium;
    use mw_world::{BlockPos, BlockRegistry, AIR};

    fn aim_down(g: &mut VoxelGame, s: &mut Survival) -> BlockPos {
        let look = FrameInput {
            mouse_delta: glam::Vec2::new(0., 4000.),
            ..FrameInput::default()
        };
        g.frame_with(&look, 0.016, s);
        for _ in 0..400 {
            let out = g.frame_with(&FrameInput::default(), 0.016, s);
            let cell = out
                .target
                .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
            if let Some(p) = cell.filter(|&p| g.block(p).is_some()) {
                return p;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("没有瞄准到方块");
    }

    fn use_once(g: &mut VoxelGame, s: &mut Survival) -> Vec<String> {
        let input = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        g.frame_with(&input, 0.016, s).notices
    }

    #[test]
    fn a_disk_goes_into_a_rack_comes_out_and_returns_when_the_rack_is_broken() {
        let (items, _) = builtin().unwrap();
        let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        let rack = g.registry().lookup("base:vault_rack").unwrap();
        g.set_block(at, rack);
        let coal = items.id("vault_disk_1").unwrap().0;
        let mut disk = mw_play::disk_for("vault_disk_2").unwrap();
        disk.insert(coal, 321);
        let stack = disk_stack(&items, &disk).unwrap();
        assert_eq!(stack_disk(&items, stack).unwrap().count(coal), 321);

        *s.inv.inv.slot_mut(0) = Some(stack);
        assert_eq!(use_once(&mut g, &mut s), ["盘已插入"]);
        assert!(s.inv.held().is_none(), "手上的盘用掉了");
        let in_rack = g.vault().racks().disk(at, 0).expect("盘在盘架里");
        assert_eq!((in_rack.medium, in_rack.count(coal)), (Medium::Item, 321));

        assert_eq!(use_once(&mut g, &mut s), ["取出一张盘"]);
        let back = s.inv.held().expect("空手右键取回盘");
        assert_eq!(stack_disk(&items, back).unwrap().count(coal), 321);
        assert!(g.vault().racks().disk(at, 0).is_none());

        *s.inv.inv.slot_mut(0) = Some(back);
        assert_eq!(use_once(&mut g, &mut s), ["盘已插入"]);
        g.set_block(at, AIR);
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let held = s.inv.held().expect("拆盘架后盘回到背包");
        assert_eq!(stack_disk(&items, held).unwrap().count(coal), 321);
        assert_eq!(g.vault().racks().disks_in(at), 0);
    }

    fn itertools(
        xs: std::ops::Range<i32>,
        ys: std::ops::Range<i32>,
        zs: std::ops::Range<i32>,
    ) -> Vec<(i32, i32, i32)> {
        let mut out = Vec::new();
        for x in xs {
            for y in ys.clone() {
                for z in zs.clone() {
                    out.push((x, y, z));
                }
            }
        }
        out
    }

    #[test]
    fn a_region_disk_seals_the_cube_above_the_port_and_puts_it_back_elsewhere() {
        let (items, _) = builtin().unwrap();
        let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        let port = g.registry().lookup("base:vault_spatial_io").unwrap();
        let stone = g.registry().lookup(mw_play::HOTBAR_NAMES[0]).unwrap();
        // 一级盘边长 4：封存口正上方，水平居中，x、z 取 -2 至 +1，y 取 +1 至 +4。
        let cell = |dx, dy, dz| at.offset([dx, dy, dz]);
        g.set_block(at, port);
        for (x, y, z) in itertools(-2..2, 1..5, -2..2) {
            g.set_block(cell(x, y, z), mw_world::AIR);
        }
        let marks = [cell(-2, 1, -2), cell(1, 4, 1), cell(0, 2, 0)];
        for p in marks {
            g.set_block(p, stone);
        }
        let outside = cell(2, 1, 0);
        g.set_block(outside, stone);
        let disk = items.id("vault_disk_region_1").unwrap();
        *s.inv.inv.slot_mut(0) = Some(mw_items::ItemStack::new(disk, 1));

        let note = use_once(&mut g, &mut s);
        assert_eq!(note, ["已封存 3 个方块"]);
        assert!(marks.iter().all(|&p| g.block(p) == Some(mw_world::AIR)));
        assert_eq!(g.block(outside), Some(stone), "区域外的方块不动");
        let held = s.inv.held().unwrap();
        assert!(items.entry(held, mw_play::REGION_ENTRY).is_some());

        // 换个地方放回：先放一块挡着，整体拒绝，一块都不放。
        g.set_block(cell(0, 2, 0), stone);
        let note = use_once(&mut g, &mut s);
        assert!(note[0].starts_with("放回失败"), "{note:?}");
        assert_eq!(g.block(cell(-2, 1, -2)), Some(mw_world::AIR));
        g.set_block(cell(0, 2, 0), mw_world::AIR);
        assert_eq!(use_once(&mut g, &mut s), ["已放回 3 个方块"]);
        assert!(marks.iter().all(|&p| g.block(p) == Some(stone)));
        let held = s.inv.held().unwrap();
        assert!(
            items.entry(held, mw_play::REGION_ENTRY).is_none(),
            "盘又空了"
        );
    }
}
