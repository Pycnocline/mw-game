//! 底座熔炉归沙盒所有（不登记为工业机器），工业机器如压机登记到工业侧；
//! 工作台右键打开三乘三合成窗口。
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn a_placed_furnace_is_owned_by_base_not_industry() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let at = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    let furnace = g.registry().lookup("base:furnace").unwrap();
    g.set_block(at, furnace);
    g.frame(&FrameInput::default(), 0.016);
    assert!(g.furnace_at(at).is_some(), "底座应接管 base:furnace");
    #[cfg(feature = "factory")]
    assert!(
        !g.industry().unwrap().is_machine(at),
        "base:furnace 不应再登记为工业机器"
    );
}

#[cfg(feature = "factory")]
#[test]
fn a_placed_press_is_registered_as_a_machine() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let at = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    let press = g.registry().lookup("base:press").unwrap();
    g.set_block(at, press);
    g.frame(&FrameInput::default(), 0.016);
    assert!(g.industry().unwrap().is_machine(at), "压机没有登记到工业侧");
}

#[test]
fn right_clicking_a_workbench_asks_for_the_crafting_window() {
    use mw_items::{ItemStack, PlayerInv};
    use mw_play::default_items;
    use mw_play::{Mode, Survival};
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv
        .set(0, Some(ItemStack::new(items.id("stone").unwrap(), 3)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, &mut s);
    let mut at = None;
    for _ in 0..400 {
        let out = g.frame_with(&FrameInput::default(), 0.016, &mut s);
        if let Some(h) = out.target {
            let p = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
            if g.block(p).is_some() {
                at = Some(p);
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let at = at.expect("没有瞄准到方块");
    g.set_block(at, g.registry().lookup("base:workbench").unwrap());
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let out = g.frame_with(&click, 0.016, &mut s);
    assert!(out.bench, "右键工作台应请求合成窗口");
    assert!(out.opened.is_none());
}
