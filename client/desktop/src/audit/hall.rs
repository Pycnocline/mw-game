//! 厂房图纸：放下终端，右键开窗，点图纸看清单，一键搭起整座芯片车间。

use super::{put, Audit};
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::Key;
use mw_world::{BlockPos, BlockRegistry};

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 厂房图纸".into());
    a.vui.ui.set_mode(Mode::Creative);
    // 界面头一次排版会关掉开着的窗口，先画一帧。
    a.shot("10-hall-before")?;
    let feet = a.game.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    // 玩家朝南，厂房从终端往南铺开。
    let terminal = BlockPos::new(x, y, z + 2);
    let id = a.game.registry().lookup("base:plant_terminal_wafer");
    put(&mut a.game, terminal, id.ok_or("缺少厂房终端")?)?;
    let middle = [terminal.x, terminal.y, terminal.z].map(|v| v as f32 + 0.5);
    a.aim(Vec3::from(middle));
    a.idle(30);
    a.frame(&FrameInput {
        slot_key: Some(8),
        ..FrameInput::default()
    });
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.idle(2);
    let open = a.vui.ui.ui.site_open();
    a.check(open, "右键厂房终端打开窗口");
    a.shot("11-hall-terminal")?;

    let button = a.vui.site_button("print_chip_shop");
    a.check(button.is_some(), "终端窗口里有芯片车间的图纸");
    let Some(button) = button else {
        return Ok(());
    };
    a.vui.press_site(&mut a.game, button);
    a.shot("12-hall-print")?;
    let said = a.vui.press_site(&mut a.game, 0);
    a.lines
        .push(format!("  - 提示：{}", said.unwrap_or_default()));
    a.press(Key::Escape);
    // 平时由主循环推进施工队列；摆完还要等厂房认出来。
    for _ in 0..600 {
        a.game.megabuild_tick();
        a.idle(1);
    }
    a.settle();
    let page = a.game.site_page_at(terminal);
    let formed = page.is_some_and(|p| !p.actions.iter().any(|x| x.key.starts_with("print_")));
    a.check(formed, "照图纸搭好，厂房成形");
    // 人站在北墙外，沿墙往东看。
    let far = [20, 1, 9].map(|v| v as f32);
    a.aim(Vec3::from(middle) + Vec3::from(far));
    a.idle(5);
    a.shot("13-hall-built")?;
    gap(a, terminal)
}

/// 在墙上拆掉一格：窗口给出看缺口的按钮，按下去视线正对那一格。
fn gap(a: &mut Audit, terminal: BlockPos) -> Result<(), String> {
    let hole = BlockPos::new(terminal.x + 3, terminal.y + 1, terminal.z - 1);
    a.game.set_block(hole, mw_world::BlockId(0));
    a.settle();
    a.idle(30);
    let page = a.game.site_page_at(terminal).ok_or("终端没有页面")?;
    a.vui.show_site(&a.game, terminal, &page, false);
    a.idle(2);
    a.shot("14-hall-gap-window")?;
    let button = a.vui.site_button("gap_look");
    a.check(button.is_some(), "墙上缺一格，窗口里有看缺口的按钮");
    let said = button.and_then(|b| a.vui.press_site(&mut a.game, b));
    a.lines
        .push(format!("  - 提示：{}", said.unwrap_or_default()));
    let look = a.game.player().look;
    let (yaw, pitch) = (look.yaw, look.pitch);
    a.aim(Vec3::new(hole.x as f32, hole.y as f32, hole.z as f32) + 0.5);
    let want = a.game.player().look;
    let near = (want.yaw - yaw).abs() < 0.01 && (want.pitch - pitch).abs() < 0.01;
    a.check(near, "视线转到缺口正中");
    a.idle(2);
    a.shot("15-hall-gap")
}
