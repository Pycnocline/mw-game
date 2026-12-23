//! 指挥视角的工程命令，以及飞行机与一键搭建的推进和绘制。

use super::{Command, Play};
use mw_crew::{Job, Order, Stall, MAX_LAYERS};
use mw_play::crew_api::CrewNotice;
use mw_scene::scene::Cube;
use winit::keyboard::KeyCode as Key;

impl Command {
    /// 下挖、加高时的层数。
    pub(super) fn layers(&self) -> i32 {
        self.extra_layers + 1
    }
}

impl Play {
    /// X 下挖、F 加高、G 整平、C 撤销、减号与等号调层数。
    pub(super) fn command_order(&mut self, key: Key) {
        match key {
            Key::Minus => {
                self.command.extra_layers = (self.command.extra_layers - 1).max(0);
            }
            Key::Equal => {
                self.command.extra_layers = (self.command.extra_layers + 1).min(MAX_LAYERS - 1);
            }
            // 联机的结论由服务端用聊天栏告知。
            Key::KeyC if self.net.is_some() => self.request_crew(Order::Cancel),
            Key::KeyC => {
                self.game.crew_cancel();
                self.push_notice(mw_ui::i18n::tr("desk.command.cancelled"));
            }
            Key::KeyX | Key::KeyF | Key::KeyG => self.send_crew(key),
            Key::KeyK => self.game.set_keeps_sites(!self.game.keeps_sites()),
            Key::BracketLeft | Key::BracketRight | Key::Backslash => self.move_cut(key),
            _ => {}
        }
    }

    /// 分层切开：从注视点地面上两层切起。
    fn move_cut(&mut self, key: Key) {
        let Some(view) = &self.command.view else {
            return;
        };
        let start = view.rig.focus().y.floor() as i32 + 1;
        let now = self.game.cutaway();
        self.game.set_cutaway(match key {
            Key::BracketLeft => Some(now.map_or(start, |top| top - 1)),
            Key::BracketRight => now.map(|top| top + 1),
            _ => None,
        });
    }

    fn send_crew(&mut self, key: Key) {
        let Some(seat) = self.command.view.as_ref().map(|v| v.seat) else {
            return;
        };
        if self.command.marks.areas().is_empty() {
            return self.push_notice(mw_ui::i18n::tr("desk.command.no_marks"));
        }
        let Some(depot) = self.game.find_depot(seat) else {
            return self.push_notice(mw_ui::i18n::tr("desk.command.no_depot"));
        };
        let material = self.vui.ui.with_survival(|s| s.inv.held().map(|h| h.item));
        if key != Key::KeyX && !material.is_some_and(|m| self.game.crew_can_place(m)) {
            return self.push_notice(mw_ui::i18n::tr("desk.command.no_material_held"));
        }
        let layers = self.command.layers();
        let marks: Vec<_> = self
            .command
            .marks
            .areas()
            .iter()
            .zip(&self.command.ground)
            .map(|(&area, (level, _))| {
                let job = match key {
                    Key::KeyX => Job::Dig(layers),
                    Key::KeyF => Job::Fill(layers),
                    _ => Job::Level(*level),
                };
                (area, job)
            })
            .collect();
        if self.net.is_some() {
            self.request_crew(Order::Work(marks));
            self.clear_marks();
            return;
        }
        let cells = self.game.crew_order(depot, &marks, material);
        if cells > 0 {
            self.clear_marks();
        }
        let count = cells.to_string();
        self.push_notice(mw_ui::i18n::tr_args(
            "desk.command.ordered",
            &[("count", &count)],
        ));
    }

    fn clear_marks(&mut self) {
        self.command.marks = Default::default();
        self.command.ground.clear();
    }

    /// 把命令交给服务端。
    fn request_crew(&mut self, order: Order) {
        if let Some(view) = &self.command.view {
            self.game.request_crew(view.seat, order);
        }
    }

    /// 单机里每帧推进工程单位，离开指挥台后照常施工；暂停时不动。
    pub(in crate::voxel_app) fn tick_crew(&mut self, dt: f32) {
        if self.net.is_some() || self.vui.ui.paused() {
            return;
        }
        #[cfg(feature = "factory")]
        if self.game.megabuild_tick().is_some() {
            self.push_notice(mw_ui::i18n::tr("desk.vui.structure.built"));
        }
        let ms = (dt * 1000.).round() as u32;
        let notice = self.vui.ui.with_survival(|s| self.game.crew_tick(ms, s));
        #[cfg(feature = "factory")]
        if notice == Some(CrewNotice::Stalled(Stall::NoMaterial)) {
            let missing = self.game.megabuild_missing();
            if !missing.is_empty() {
                let list: Vec<_> = missing
                    .iter()
                    .take(3)
                    .map(|(n, c)| format!("{n}×{c}"))
                    .collect();
                self.push_notice(mw_ui::i18n::tr_args(
                    "desk.vui.structure.haul_missing",
                    &[("list", &list.join(" "))],
                ));
                return;
            }
        }
        let key = match notice {
            Some(CrewNotice::Stalled(Stall::NoMaterial)) => "desk.command.stall_material",
            Some(CrewNotice::Stalled(Stall::DepotFull)) => "desk.command.stall_full",
            Some(CrewNotice::Finished) => "desk.command.finished",
            None => return,
        };
        self.push_notice(mw_ui::i18n::tr(key));
    }

    /// 工程单位的样子。飞行机：机身加两侧旋翼，施工时下方亮一道光。
    /// 工程车：履带、车身、驾驶室，施工时伸出铲臂。
    pub(in crate::voxel_app) fn drone_cubes(&self) -> Vec<Cube> {
        let mut out = Vec::new();
        for (p, working) in self.game.crew_trucks() {
            let cube = |dx: f32, dy: f32, dz: f32, size: [f32; 3], color| Cube {
                center: [
                    f64::from(p.x + dx),
                    f64::from(p.y + dy),
                    f64::from(p.z + dz),
                ],
                size,
                color,
                glow: 0.15,
            };
            out.push(cube(0., 0.15, -0.35, [0.9, 0.3, 0.2], 0x30343c));
            out.push(cube(0., 0.15, 0.35, [0.9, 0.3, 0.2], 0x30343c));
            out.push(cube(0., 0.45, 0., [0.8, 0.3, 0.7], 0xe8a21c));
            out.push(cube(-0.18, 0.8, 0., [0.35, 0.4, 0.45], 0xf2d27a));
            let reach = if working { 0.8 } else { 0.45 };
            out.push(cube(reach, 0.65, 0., [0.5, 0.12, 0.12], 0x30343c));
            out.push(cube(reach + 0.3, 0.55, 0., [0.18, 0.3, 0.4], 0x8a8f98));
        }
        for (p, working) in self.game.crew_drones() {
            let cube = |dx: f32, dy: f32, size: [f32; 3], color, glow| Cube {
                center: [f64::from(p.x + dx), f64::from(p.y + dy), f64::from(p.z)],
                size,
                color,
                glow,
            };
            out.push(cube(0., 0., [0.6, 0.3, 0.6], 0xffb24a, 0.3));
            out.push(cube(-0.45, 0.18, [0.4, 0.06, 0.2], 0x30343c, 0.));
            out.push(cube(0.45, 0.18, [0.4, 0.06, 0.2], 0x30343c, 0.));
            if working {
                out.push(cube(0., -0.65, [0.1, 1.0, 0.1], 0x8ce0d2, 1.0));
            }
        }
        out
    }
}
