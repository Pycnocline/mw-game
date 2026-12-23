//! 大型设备逐件右键：站在正面走过去点一下，每一件都要打开自己的窗口。
//!
//! 占不到 [`LARGE`] 格的机器由 `usable_blocks` 查。

use super::{put, Audit};
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, AIR};

/// 除主格外至少占这么多格才算大型设备。
const LARGE: usize = 30;
/// 本来就没有自己窗口的：小变压器只管接线，岸桥由港口调度台管。
const SILENT: [&str; 2] = ["transformer_t4", "quay_crane_t4"];

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 大型设备逐件右键".into());
    a.game.set_flying(false);
    // 界面头一次排版会关掉开着的窗口，先画一帧。
    a.shot("20-parts-before")?;
    let mut last = String::new();
    for id in (1..a.game.registry().len() as u32).map(BlockId) {
        let reg = a.game.registry();
        let large = matches!(reg.body(id), Some(Body::Home(cells)) if cells.len() >= LARGE);
        let Some(def) = reg.def(id).filter(|_| large && reg.is_usable(id)) else {
            continue;
        };
        // 四个朝向各有一个编号，只点朝北的，正面对着玩家。
        let name = def
            .name
            .split(':')
            .take(2)
            .last()
            .unwrap_or_default()
            .to_owned();
        if name != last && !SILENT.contains(&name.as_str()) {
            click(a, id, &name)?;
            last = name;
        }
    }
    Ok(())
}

fn click(a: &mut Audit, id: BlockId, name: &str) -> Result<(), String> {
    let feet = a.game.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    // 设备从主格往南、往两边铺开，不会压到人。
    let at = BlockPos::new(x, y, z + 2);
    put(&mut a.game, at, id)?;
    a.idle(8);
    // 主格常是一块地板，先朝脚面高度瞄才不会从上面越过去；正面缩在格子里面的，再往高处瞄。
    let mut open = false;
    for height in [0.05, 0.4, 0.9] {
        a.aim(Vec3::new(x as f32 + 0.5, y as f32 + height, z as f32 + 2.5));
        a.frame(&FrameInput::default());
        a.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        a.idle(2);
        open = !matches!(a.vui.ui.ui.screen, Screen::Hud) || a.vui.ui.ui.site_open();
        if open {
            break;
        }
    }
    a.check(open, &format!("{name} 右键打开窗口"));
    a.shot(&format!("part-{}", name.replace(':', "_")))?;
    if open {
        a.press(Key::Escape);
    }
    put(&mut a.game, at, AIR)?;
    a.idle(4);
    Ok(())
}
