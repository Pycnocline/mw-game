#![cfg(feature = "vault")]
use mw_items::PlayerInv;
use mw_play::default_items;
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
    // 封存区可能跨到邻近区块，先让周围流入。
    for _ in 0..100 {
        g.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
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
    let (items, _) = default_items().unwrap();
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
    let in_rack = g.vault().unwrap().racks().disk(at, 0).expect("盘在盘架里");
    assert_eq!((in_rack.medium, in_rack.count(coal)), (Medium::Item, 321));

    // 空手右键开驱动器窗口，盘留在盘架里；取盘在窗口里做。
    assert!(use_once(&mut g, &mut s).is_empty());
    assert!(g.vault().unwrap().racks().disk(at, 0).is_some());
    let back = g.drive_eject(at, 0).expect("窗口里取回盘");
    assert_eq!(stack_disk(&items, back).unwrap().count(coal), 321);
    assert!(g.vault().unwrap().racks().disk(at, 0).is_none());

    *s.inv.inv.slot_mut(0) = Some(back);
    assert_eq!(use_once(&mut g, &mut s), ["盘已插入"]);
    g.set_block(at, AIR);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let held = s.inv.held().expect("拆盘架后盘回到背包");
    assert_eq!(stack_disk(&items, held).unwrap().count(coal), 321);
    assert_eq!(g.vault().unwrap().racks().disks_in(at), 0);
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
    let (items, _) = default_items().unwrap();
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
    let marks = [cell(-2, 1, -2), cell(1, 4, 1), cell(0, 3, 0)];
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
    g.set_block(cell(0, 3, 0), stone);
    let note = use_once(&mut g, &mut s);
    assert!(note[0].starts_with("放回失败"), "{note:?}");
    assert_eq!(g.block(cell(-2, 1, -2)), Some(mw_world::AIR));
    g.set_block(cell(0, 3, 0), mw_world::AIR);
    assert_eq!(use_once(&mut g, &mut s), ["已放回 3 个方块"]);
    assert!(marks.iter().all(|&p| g.block(p) == Some(stone)));
    let held = s.inv.held().unwrap();
    assert!(
        items.entry(held, mw_play::REGION_ENTRY).is_none(),
        "盘又空了"
    );
}

#[test]
fn the_wrench_turns_destroying_overflow_on_a_bulk_vault_on_and_off() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_down(&mut g, &mut s);
    let core = g.registry().lookup("base:vault_bulk_core").unwrap();
    g.set_block(at, core);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let wrench = items.id("flow_tool").unwrap();
    *s.inv.inv.slot_mut(0) = Some(mw_items::ItemStack::new(wrench, 1));
    let said = use_once(&mut g, &mut s);
    assert!(
        said[0].contains("指定"),
        "没指定物品时只提示先指定：{said:?}"
    );

    let coal = items.id("vault_disk_1").unwrap();
    *s.inv.inv.slot_mut(0) = Some(mw_items::ItemStack::new(coal, 1));
    assert!(use_once(&mut g, &mut s)[0].contains("超量销毁：关"));
    *s.inv.inv.slot_mut(0) = Some(mw_items::ItemStack::new(wrench, 1));
    assert!(use_once(&mut g, &mut s)[0].contains("超量销毁：开"));
    let on = |g: &mut VoxelGame| g.vault().unwrap().bulk_view(at).unwrap().void_overflow;
    assert!(on(&mut g));
    assert!(use_once(&mut g, &mut s)[0].contains("超量销毁：关"));
    assert!(!on(&mut g));
}
