//! 监控屏的宿主入口：右键换探头，和把正在放画面的屏列成景象（单机直接画，联机随区块下发）。

use crate::FactoryState;
use mw_mod_camera::{layout, next_binding, Binding, Panel, Placed, ScreenSnapshot, SCREEN_ID};
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;

impl FactoryState {
    /// 这一格是不是监控屏。
    pub fn monitor_at(&self, pos: BlockPos) -> bool {
        let key = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
        self.sites
            .as_ref()
            .and_then(|s| s.snapshot::<ScreenSnapshot>())
            .is_some_and(|v| v.contains_key(&key))
    }

    /// 右键监控屏：按位置顺序换下一个探头，轮完关掉。不是监控屏返回 `false`。
    pub fn cycle_monitor(&mut self, pos: BlockPos) -> Result<bool, String> {
        if !self.monitor_at(pos) {
            return Ok(false);
        }
        let cell = [pos.x, pos.y, pos.z];
        let now = self
            .monitor_panels()
            .into_iter()
            .find(|p| p.pos == cell)
            .and_then(|p| p.camera);
        let cameras: Vec<[i32; 3]> = self
            .cameras()
            .into_iter()
            .map(|(p, _)| [p.x, p.y, p.z])
            .collect();
        let (op, args) = match next_binding(now, &cameras) {
            Binding::Camera([x, y, z]) => ("bind", format!("{x} {y} {z}")),
            _ => ("off", String::new()),
        };
        let sites = self.sites.as_mut().ok_or("没有站点宿主")?;
        sites.command(SCREEN_ID, op, pos, &args)?;
        Ok(true)
    }

    /// 各屏放什么。
    fn monitor_panels(&self) -> Vec<Panel> {
        let views = self
            .sites
            .as_ref()
            .and_then(|s| s.snapshot::<ScreenSnapshot>());
        let screens: Vec<Placed> = views
            .into_iter()
            .flatten()
            .map(|(p, v)| Placed {
                pos: [p.x, p.y, p.z],
                face: v.face,
                binding: v.binding,
            })
            .collect();
        layout(&screens)
    }

    pub(crate) fn monitor_spectacles(&self) -> Vec<Spectacle> {
        self.monitor_panels()
            .into_iter()
            .filter_map(|panel| {
                let [x, y, z] = panel.camera?;
                let camera = BlockPos::new(x, y, z);
                let view = self.camera_at(camera);
                Some(Spectacle {
                    kind: SpectacleKind::Monitor {
                        face: panel.face,
                        cell: [panel.col, panel.row, panel.cols, panel.rows],
                        camera,
                        look: view.as_ref().map_or(0, |v| v.facing),
                    },
                    at: BlockPos::new(panel.pos[0], panel.pos[1], panel.pos[2]),
                    radius: view.as_ref().map_or(0, |v| v.range),
                    // 探头没了或没电：没有信号。
                    permille: if view.is_some_and(|v| v.powered) {
                        1000
                    } else {
                        0
                    },
                })
            })
            .collect()
    }
}
