//! 传送与路标命令。

use super::super::Overlay;
use glam::Vec3;
use mw_chat::{TpTarget, WaypointOp};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

/// 传送允许的垂直绝对坐标上限（单位：格）。
const MAX_TP_Y: f64 = 1e5;

fn validate_tp_dest(d: [f64; 3]) -> Result<Vec3, String> {
    if !d.iter().all(|v| v.is_finite()) {
        return Err(tr("desk.exec.tp_invalid"));
    }
    let limit = mw_world::HORIZONTAL_LIMIT_F32 as f64;
    if !mw_world::in_horizontal_bounds_f64(d[0], d[2])
        || d[0].abs() > limit
        || d[2].abs() > limit
        || d[1].abs() >= MAX_TP_Y
    {
        return Err(tr_args(
            "desk.exec.tp_far",
            &[("limit", &mw_world::HORIZONTAL_LIMIT.to_string())],
        ));
    }
    Ok(Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32))
}

impl Overlay {
    pub(super) fn teleport(&mut self, target: TpTarget, here: Vec3, game: &mut VoxelGame) {
        let dest = match target {
            TpTarget::Coords([x, y, z]) => Some([
                x.resolve(f64::from(here.x)),
                y.resolve(f64::from(here.y)),
                z.resolve(f64::from(here.z)),
            ]),
            TpTarget::Spawn => {
                let s = game.spawn();
                Some([f64::from(s.x), f64::from(s.y), f64::from(s.z)])
            }
            TpTarget::Home => match self.waypoints.home {
                Some(h) => Some(stand_f64(h)),
                None => {
                    self.fail(tr("desk.exec.tp_nohome"));
                    None
                }
            },
            TpTarget::Waypoint(name) => match self.waypoints.find(&name) {
                Some(w) => Some(stand_f64(w.pos)),
                None => {
                    self.fail(tr_args("desk.exec.wp_unknown", &[("name", &name)]));
                    None
                }
            },
        };
        let Some(d) = dest else { return };
        let d = match validate_tp_dest(d) {
            Ok(v) => v,
            Err(msg) => return self.fail(msg),
        };
        game.teleport(d);
        self.ok(tr_args(
            "desk.exec.tp_ok",
            &[
                ("x", &format!("{:.1}", d.x)),
                ("y", &format!("{:.1}", d.y)),
                ("z", &format!("{:.1}", d.z)),
            ],
        ));
    }

    pub(super) fn waypoint(&mut self, op: WaypointOp, here: Vec3) {
        match op {
            WaypointOp::Add(name) => {
                let Some(at) = try_cell(here) else {
                    return self.fail(tr_args(
                        "desk.exec.wp_out_of_range",
                        &[("limit", &mw_world::HORIZONTAL_LIMIT.to_string())],
                    ));
                };
                if name.trim().is_empty() {
                    return self.fail(tr("desk.exec.wp_empty_name"));
                }
                match self.waypoints.add(&name, at) {
                    Ok(()) => self.ok(tr_xyz("desk.exec.wp_added", at, &[("name", name.trim())])),
                    Err(e) => self.fail(e),
                }
            }
            WaypointOp::Remove(name) => {
                if self.waypoints.remove(&name) {
                    self.ok(tr_args("desk.exec.wp_removed", &[("name", &name)]));
                } else {
                    self.fail(tr_args("desk.exec.wp_unknown", &[("name", &name)]));
                }
            }
            WaypointOp::List => {
                if self.waypoints.list().is_empty() {
                    return self.ok(tr("desk.exec.wp_none"));
                }
                let rows: Vec<String> = self
                    .waypoints
                    .list()
                    .iter()
                    .map(|w| tr_xyz("desk.exec.wp_row", w.pos, &[("name", &w.name)]))
                    .collect();
                self.ok(rows.join("\n"));
            }
        }
    }
}

/// 安全将脚底位置向下取整为格坐标；非有限或超出水平边界时返回 `None`。
pub(super) fn try_cell(p: Vec3) -> Option<[i32; 3]> {
    let x = mw_world::floor_to_coord(f64::from(p.x))?;
    let y = mw_world::floor_to_coord(f64::from(p.y))?;
    let z = mw_world::floor_to_coord(f64::from(p.z))?;
    mw_world::in_horizontal_bounds(i64::from(x), i64::from(z)).then_some([x, y, z])
}

/// 将脚底位置向下取整为格坐标；非有限或越界时返回原点，避免静默截断。
pub(super) fn cell(p: Vec3) -> [i32; 3] {
    try_cell(p).unwrap_or([0, 0, 0])
}

/// 站在这一格正中（双精度，便于先校验边界再转 `f32`）。
fn stand_f64(c: [i32; 3]) -> [f64; 3] {
    [
        f64::from(c[0]) + 0.5,
        f64::from(c[1]),
        f64::from(c[2]) + 0.5,
    ]
}

/// 带 x y z 三个坐标参数的翻译。
pub(super) fn tr_xyz(key: &str, at: [i32; 3], extra: &[(&str, &str)]) -> String {
    let [x, y, z] = at.map(|v| v.to_string());
    let mut args = vec![("x", x.as_str()), ("y", y.as_str()), ("z", z.as_str())];
    args.extend_from_slice(extra);
    tr_args(key, &args)
}
