//! 场景清单：先世界与背包，再逐个方块，再昼夜。

use super::Audit;
use crate::survival::Mode;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};

pub(super) fn all(a: &mut Audit) -> Result<(), String> {
    a.set_hour(12.);
    if std::env::var("MW_AUDIT_ONLY").as_deref() == Ok("casting") {
        return super::casting::scene(a);
    }
    #[cfg(feature = "factory")]
    if std::env::var("MW_AUDIT_ONLY").as_deref() == Ok("hall") {
        return super::hall::scene(a);
    }
    if std::env::var("MW_AUDIT_ONLY").as_deref() == Ok("parts") {
        return super::parts::scene(a);
    }
    if std::env::var("MW_AUDIT_ONLY").as_deref() == Ok("blocks") {
        super::casting::scene(a)?;
        a.placement()?;
        return a.usable_blocks();
    }
    a.lines.push("## 世界与界面".into());
    a.shot("01-world-day")?;
    inventory(a)?;
    looks(a)?;
    super::casting::scene(a)?;
    a.lines.push("## 放置".into());
    a.placement()?;
    a.lines.push("## 可交互方块".into());
    a.usable_blocks()?;
    super::parts::scene(a)?;
    a.lines.push("## 昼夜".into());
    if std::env::var_os("MW_AUDIT_SWEEP").is_some() {
        for h in 0..24 {
            a.set_hour(h as f32);
            a.shot(&format!("sweep-{h:02}"))?;
        }
    }
    for (name, hours) in [
        ("dusk", 18.5),
        ("night", 23.5),
        ("dawn", 5.5),
        ("noon", 12.),
    ] {
        a.set_hour(hours);
        a.shot(&format!("clock-{name}"))?;
    }
    Ok(())
}

/// 生存背包带物品（看图标和数量）、创造物品栏、快捷栏、生物。
fn looks(a: &mut Audit) -> Result<(), String> {
    a.vui.ui.set_mode(Mode::Survival);
    a.vui.ui.clear_inventory();
    for (k, n) in [
        ("stone", 64),
        ("plank", 40),
        ("iron_ingot", 12),
        ("coal", 8),
        ("workbench", 1),
        ("furnace", 1),
        ("press", 2),
        ("chest", 3),
        ("generator", 1),
    ] {
        if a.vui.ui.give(k, n).is_err() {
            a.fail(&format!("给不出物品 {k}"));
        }
    }
    a.shot("03-survival-hotbar")?;
    a.press(Key::Inventory);
    a.shot("04-survival-inventory-items")?;
    a.press(Key::Escape);
    a.vui.ui.set_mode(Mode::Creative);
    a.press(Key::Inventory);
    a.shot("05-creative-palette")?;
    let open = matches!(a.vui.ui.ui.screen, Screen::Creative(_));
    a.check(open, "创造模式按 E 打开创造物品栏");
    a.press(Key::Escape);
    a.vui.ui.set_mode(Mode::Survival);
    let feet = a.game.player().body.pos.as_vec3();
    for i in 0..4 {
        a.game
            .spawn_wanderer_at([feet.x + 3. + i as f32, feet.y, feet.z - 4.]);
    }
    a.aim(glam::Vec3::new(feet.x + 4.5, feet.y + 1., feet.z - 4.));
    a.idle(30);
    a.shot("06-mobs")?;
    Ok(())
}

fn inventory(a: &mut Audit) -> Result<(), String> {
    a.press(Key::Inventory);
    a.frame(&FrameInput::default());
    a.shot("02-inventory")?;
    let opened = !matches!(a.vui.ui.ui.screen, Screen::Hud);
    a.check(opened, "按 E 打开背包/创造物品栏");
    a.press(Key::Escape);
    a.idle(2);
    Ok(())
}
