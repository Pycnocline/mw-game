//! 砂床：摆好篝火、砂床和铜钟，右键开窗，挖槽、调锡、开炉，看铜水和成品。

use super::{put, Audit};
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::casting::CastingCmd;
use mw_ui::{Key, Screen};
use mw_world::{BlockPos, BlockRegistry};

/// 能一锅浇满镐、斧、铲的槽：两端的格子。
const GROOVES: [[(u8, u8); 2]; 4] = [
    [(1, 8), (16, 8)],
    [(9, 5), (9, 7)],
    [(16, 5), (16, 7)],
    [(12, 9), (12, 10)],
];

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 砂床浇铸".into());
    a.vui.ui.set_mode(Mode::Survival);
    a.vui.ui.clear_inventory();
    let feet = a.game.player().body.pos;
    let bed = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    for (step, name) in [
        ([0, 0, 0], "base:casting_bed"),
        ([0, 0, -1], "base:campfire_copper"),
        ([0, 0, 1], "base:bronze_bell"),
    ] {
        let id = a.game.registry().lookup(name);
        put(&mut a.game, bed.offset(step), id.ok_or(name)?)?;
    }
    for (key, n) in [("copper_ingot", 16), ("tin_ore", 4)] {
        a.vui.ui.give(key, n).map_err(|_| format!("给不出 {key}"))?;
    }
    a.aim(Vec3::new(
        bed.x as f32 + 0.5,
        bed.y as f32 + 0.4,
        bed.z as f32 + 0.5,
    ));
    a.idle(30);
    a.shot("07-casting-blocks")?;

    // 空手格右键，免得手里的矿石先被篝火之类的用掉。
    a.frame(&FrameInput {
        slot_key: Some(8),
        ..FrameInput::default()
    });
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.idle(2);
    let open = matches!(a.vui.ui.ui.screen, Screen::Casting(_));
    a.check(open, "右键砂床打开浇铸窗口");
    for [(x0, y0), (x1, y1)] in GROOVES {
        for y in y0..=y1 {
            for x in x0..=x1 {
                a.vui
                    .apply_casting(&mut a.game, CastingCmd::Dig((x, y), true));
            }
        }
    }
    a.idle(2);
    a.shot("08-casting-carved")?;
    a.vui.apply_casting(&mut a.game, CastingCmd::Pour);
    a.idle(25);
    a.shot("09-casting-flow")?;
    a.idle(240);
    a.shot("10-casting-done")?;
    let learned = a.game.casting_learned(0);
    a.check(learned, "一锅浇满三件青铜工具并记住手艺");
    a.press(Key::Escape);
    a.vui.ui.clear_inventory();
    Ok(())
}
