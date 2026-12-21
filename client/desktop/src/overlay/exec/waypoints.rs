//! 传送与路标命令。

use super::super::Overlay;
use glam::Vec3;
use mw_chat::{TpTarget, WaypointOp};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    pub(super) fn teleport(&mut self, target: TpTarget, here: Vec3, game: &mut VoxelGame) {
        let dest = match target {
            TpTarget::Coords([x, y, z]) => Some(Vec3::new(
                x.resolve(here.x as f64) as f32,
                y.resolve(here.y as f64) as f32,
                z.resolve(here.z as f64) as f32,
            )),
            TpTarget::Spawn => Some(game.spawn()),
            TpTarget::Home => match self.waypoints.home {
                Some(h) => Some(stand(h)),
                None => {
                    self.fail(tr("desk.exec.tp_nohome"));
                    None
                }
            },
            TpTarget::Waypoint(name) => match self.waypoints.find(&name) {
                Some(w) => Some(stand(w.pos)),
                None => {
                    self.fail(tr_args("desk.exec.wp_unknown", &[("name", &name)]));
                    None
                }
            },
        };
        let Some(d) = dest else { return };
        if !(d.x.abs() < 3e7 && d.z.abs() < 3e7 && d.y.abs() < 1e5) {
            return self.fail(tr("desk.exec.tp_far"));
        }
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
                let at = cell(here);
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

pub(super) fn cell(p: Vec3) -> [i32; 3] {
    [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32]
}

/// 站在这一格正中。
pub(super) fn stand(c: [i32; 3]) -> Vec3 {
    Vec3::new(c[0] as f32 + 0.5, c[1] as f32, c[2] as f32 + 0.5)
}

/// 带 x y z 三个坐标参数的翻译。
pub(super) fn tr_xyz(key: &str, at: [i32; 3], extra: &[(&str, &str)]) -> String {
    let [x, y, z] = at.map(|v| v.to_string());
    let mut args = vec![("x", x.as_str()), ("y", y.as_str()), ("z", z.as_str())];
    args.extend_from_slice(extra);
    tr_args(key, &args)
}
