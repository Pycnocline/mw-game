//! 打开自动代玩留下的存档，走到每种设备跟前看外观、开窗口，逐项截图。

use super::Audit;
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};
use mw_world::{BlockPos, BlockRegistry};
use std::path::{Path, PathBuf};

/// 站在离设备多远的地方看，格。
const STAND: i32 = 3;

/// 要看的存档，没设就跑平常的自查。
pub(super) fn save_dir() -> Option<PathBuf> {
    std::env::var_os("MW_AUDIT_SAVE").map(PathBuf::from)
}

/// 清单里每种设备的第一台。
fn places(save: &Path) -> Result<Vec<(String, BlockPos)>, String> {
    let list = save.join("places.txt");
    let text = std::fs::read_to_string(&list).map_err(|e| format!("{}：{e}", list.display()))?;
    let mut out: Vec<(String, BlockPos)> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let key = words.next().ok_or("清单有空行")?;
        let at: Vec<i32> = words.filter_map(|w| w.parse().ok()).collect();
        let [x, y, z] = at[..] else {
            return Err(format!("清单这一行读不懂：{line}"));
        };
        if !out.iter().any(|(k, _)| k == key) {
            out.push((key.to_owned(), BlockPos::new(x, y, z)));
        }
    }
    Ok(out)
}

pub(super) fn all(a: &mut Audit, save: &Path) -> Result<(), String> {
    a.vui.ui.set_mode(Mode::Survival);
    a.vui.ui.clear_inventory();
    a.set_hour(12.);
    a.lines.push("## 自动代玩的存档".into());
    for (key, at) in places(save)? {
        visit(a, &key, at)?;
    }
    Ok(())
}

fn center(p: BlockPos) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32) + Vec3::splat(0.5)
}

fn visit(a: &mut Audit, key: &str, at: BlockPos) -> Result<(), String> {
    a.game.teleport(center(at) + Vec3::Y);
    for _ in 0..600 {
        a.idle(1);
        if !a.game.teleporting() && a.game.block(at).is_some() {
            break;
        }
    }
    a.settle();
    let Some(spot) = stand(a, at) else {
        a.fail(&format!("{key} 四周没有能站着看见它的地方"));
        return Ok(());
    };
    a.game.teleport(center(spot) - Vec3::Y * 0.5);
    a.settle();
    a.aim(center(at));
    a.idle(5);
    a.shot(&format!("tour-{key}"))?;
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.idle(2);
    if !matches!(a.vui.ui.ui.screen, Screen::Hud) {
        a.shot(&format!("tour-{key}-window"))?;
        a.press(Key::Escape);
        a.idle(2);
    }
    a.ok(&format!("看过 {key}"));
    Ok(())
}

/// 离设备几格、站得住又看得见它的格子，越远越好，看得到周围。
fn stand(a: &Audit, at: BlockPos) -> Option<BlockPos> {
    let solid = |p: BlockPos| {
        let id = a.game.block(p);
        id.is_some_and(|id| a.game.registry().is_solid(id))
    };
    let around = (-STAND..=STAND).flat_map(|x| (-STAND..=STAND).map(move |z| (x, z)));
    let mut spots: Vec<BlockPos> = around
        .filter(|&(x, z)| x.abs().max(z.abs()) >= 2)
        .flat_map(|(x, z)| [0, 1, -1].map(|y| at.offset([x, y, z])))
        .filter(|&p| {
            let [above, below] = [1, -1].map(|y| p.offset([0, y, 0]));
            solid(below) && !solid(p) && !solid(above)
        })
        .collect();
    spots.sort_by_key(|p| {
        let (x, z) = (p.x - at.x, p.z - at.z);
        (-(x * x + z * z).min(10), p.x, p.y, p.z)
    });
    spots.into_iter().find(|p| {
        let eye = center(*p) + Vec3::Y * 1.12;
        let way = (center(at) - eye).normalize_or_zero();
        a.game.pick_far(eye, way, 5.0) == Some([at.x, at.y, at.z])
    })
}
