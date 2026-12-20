//! 发电机窗口：能打开，放进去的燃料倒进油箱，发电机被拆则关窗。

use super::*;

fn placed(g: &mut VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let gen = g.registry().lookup("base:generator").unwrap();
    g.set_block(at, gen);
    g.frame(&FrameInput::default(), 0.016);
    at
}

#[test]
fn a_generator_opens_a_fuel_window() {
    let mut g = game();
    let at = placed(&mut g);
    assert!(g.industry().is_some_and(|i| i.is_generator(at)));
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    vui.open_machine(&mut g, at);
    assert!(vui.ui.machine_open());
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(vui.ui.machine_open(), "窗口保持打开");
    vui.run(&mut g, &ctx, sized(escape()), &|_| {});
    assert!(!vui.ui.machine_open());
}

#[test]
fn breaking_the_generator_under_an_open_window_closes_it() {
    let mut g = game();
    let at = placed(&mut g);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_machine(&mut g, at);
    g.set_block(at, mw_world::AIR);
    g.frame(&FrameInput::default(), 0.016);
    vui.run(
        &mut g,
        &egui::Context::default(),
        Default::default(),
        &|_| {},
    );
    assert!(!vui.ui.machine_open());
}
