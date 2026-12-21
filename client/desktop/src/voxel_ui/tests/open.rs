//! 右键机器要打开窗口：创造和生存一样，手里拿着机器也一样。

use super::*;

mod generator;
mod remote;
use mw_items::ItemStack;
use mw_play::default_items;
use mw_play::Mode;

fn point_down(g: &mut VoxelGame, vui: &mut VoxelUi) -> BlockPos {
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    vui.frame(g, &look, 0.016);
    for _ in 0..400 {
        let out = vui.frame(g, &FrameInput::default(), 0.016);
        if let Some(h) = out.target {
            let p = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
            if g.block(p).is_some() {
                return p;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("没有瞄准到方块");
}

#[test]
fn right_clicking_a_press_opens_its_window_in_creative_and_it_stays_open() {
    let mut g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    let (items, _) = default_items().unwrap();
    vui.ui.player_mut().sync(&items);
    vui.ui
        .player_mut()
        .inv
        .set(0, Some(ItemStack::new(items.id("press").unwrap(), 3)));
    if vui.ui.mode() != Mode::Creative {
        vui.ui.toggle_mode().unwrap();
    }
    let at = point_down(&mut g, &mut vui);
    let press = g.registry().lookup("base:press").unwrap();
    g.set_block(at, press);
    vui.frame(&mut g, &FrameInput::default(), 0.016);
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    vui.frame(&mut g, &click, 0.016);
    assert!(vui.ui.machine_open(), "右键冲压机应打开机器窗口");
    for _ in 0..3 {
        vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
        assert!(vui.ui.machine_open(), "窗口不该自己关掉");
    }
}
