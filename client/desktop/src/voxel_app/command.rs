//! 指挥台：单机里右键指挥台进入俯视视角，平移缩放旋转，拖框标记区域。
//!
//! 镜头与框选规则在 `mw-command`；这里只做输入翻译、在世界里找落点和画标记。
//! 进入后玩家人物留在原地，受伤、指挥台被拆或打开别的界面时自动退出。

use super::Play;

mod orders;
mod panel;
use glam::{Vec2, Vec3};
use mw_command::{Area, Marks, Rig};
use mw_play::{FrameOutput, VoxelGame};
use mw_scene::scene::Cube;
use std::collections::HashSet;
use winit::{
    event::{MouseButton, MouseScrollDelta},
    keyboard::KeyCode as Key,
};

/// 指挥范围：注视点离指挥台的最远水平距离，格。超出视距的地方由区块流另外加载。
const RANGE: f32 = 512.;
/// 平移速度：每秒移动镜头距离的这个倍数。
const PAN_PER_DISTANCE: f32 = 0.9;
/// 找地面时在注视点上下各看多少格。
const ABOVE: i32 = 40;
const DEPTH: i32 = 96;
/// 注视点离载入范围边缘至少这么远，格。
const EDGE: f32 = 40.;
/// 一帧最多画多少个标记小块。
const MAX_CUBES: usize = 6000;

/// 指挥台状态。标记在退出后保留，直到返回标题。
#[derive(Default)]
pub(super) struct Command {
    view: Option<View>,
    /// 本帧有键被指挥视角用掉，界面层不能再收到。
    swallow: bool,
    marks: Marks,
    /// 每块标记的起拖高度与边框各列的地面格，与 `marks` 一一对应。
    ground: Vec<(i32, Vec<[i32; 3]>)>,
    /// 下挖、加高的层数减一。
    extra_layers: i32,
}

struct View {
    rig: Rig,
    seat: [i32; 3],
    health: u32,
    held: HashSet<Key>,
    hover: Option<[i32; 3]>,
    drag: Option<[i32; 3]>,
}

impl Command {
    pub(super) fn active(&self) -> bool {
        self.view.is_some()
    }

    /// 本帧的键盘事件是否要对界面层隐藏。每帧取一次。
    pub(super) fn take_swallow(&mut self) -> bool {
        std::mem::take(&mut self.swallow) || self.view.is_some()
    }

    pub(super) fn camera(&self) -> Option<(Vec3, Vec3)> {
        self.view.as_ref().map(|v| (v.rig.eye(), v.rig.forward()))
    }

    /// 指挥视角下的最远可见距离下限。
    pub(super) fn far(&self) -> Option<f32> {
        self.view.as_ref().map(|v| v.rig.distance() * 3. + 160.)
    }

    /// 画面上的标记：已标区域、正在拖的框和鼠标指着的格。
    pub(super) fn cubes(&self, game: &VoxelGame) -> Vec<Cube> {
        let mut out = Vec::new();
        let Some(v) = &self.view else { return out };
        for cell in self.ground.iter().flat_map(|g| &g.1) {
            out.push(lid(*cell, 0xffa940, 1.0));
        }
        let pointed = v.hover.map(|h| [h[0], h[2]]);
        if let (Some(from), Some(to)) = (v.drag, pointed) {
            let area = Area::drag([from[0], from[2]], to);
            for c in outline(game, area, v.rig.focus().y) {
                out.push(lid(c, 0x7fd0ff, 1.0));
            }
        } else if let Some(h) = v.hover {
            out.push(lid(h, 0xffffff, 0.6));
        }
        out.truncate(MAX_CUBES);
        out
    }
}

/// 盖在一格顶面上的薄片。
fn lid(cell: [i32; 3], color: u32, width: f32) -> Cube {
    Cube {
        center: [
            cell[0] as f32 + 0.5,
            cell[1] as f32 + 1.04,
            cell[2] as f32 + 0.5,
        ],
        size: [width, 0.08, width],
        color,
        glow: 0.8,
    }
}

/// 区域边框每一列贴着地面的格子。
fn outline(game: &VoxelGame, area: Area, around: f32) -> Vec<[i32; 3]> {
    let top = around.floor() as i32 + ABOVE;
    area.border()
        .filter_map(|[x, z]| {
            let y = game.surface_below(x, z, top, DEPTH)?;
            Some([x, y, z])
        })
        .collect()
}

impl Play {
    /// 本帧右键点了指挥台就坐进去。联机暂不支持。
    pub(super) fn try_open_command(&mut self, used: bool, out: &FrameOutput) {
        let Some(hit) = out.target.filter(|_| used && !self.command.active()) else {
            return;
        };
        let seat = hit.cell.to_array();
        if !self.game.is_command_post(seat) || out.vitals.dead {
            return;
        }
        if self.net.is_some() {
            self.push_notice(mw_ui::i18n::tr("desk.command.local_only"));
            return;
        }
        let dir = self.game.player().look.direction();
        let at = hit.cell.as_vec3() + Vec3::splat(0.5);
        self.command.view = Some(View {
            rig: Rig::new(at, dir.x.atan2(-dir.z), RANGE),
            seat,
            health: out.vitals.health,
            held: HashSet::new(),
            hover: None,
            drag: None,
        });
        self.grab(false);
        let radius = self.game.view_distance() as f32 * 16.;
        if let Some((voxels, _)) = self.gpu.voxels() {
            voxels.fog = [radius * 0.9 + 40., radius + 120.];
        }
    }

    pub(super) fn close_command(&mut self) {
        if self.command.view.take().is_none() {
            return;
        }
        self.game.set_cutaway(None);
        self.game.watch_at(None);
        super::view::fit_fog(&mut self.gpu, self.game.view_distance());
        if !self.vui.ui.open() && !self.overlay.captures() {
            self.grab(true);
        }
    }

    /// 每帧：平移、贴地、找鼠标指着的格，并处理该退出的情况。
    pub(super) fn tick_command(&mut self, dt: f32, out: &FrameOutput) {
        let size = self.window.inner_size();
        let scale = self.window.scale_factor() as f32;
        let size = Vec2::new(size.width as f32, size.height as f32) / scale;
        let cursor = Vec2::new(self.cursor.0, self.cursor.1);
        let Some(v) = &mut self.command.view else {
            return;
        };
        let hurt = out.vitals.dead || out.vitals.health < v.health;
        v.health = out.vitals.health;
        if hurt
            || self.locked
            || self.vui.ui.open()
            || self.overlay.captures()
            || !self.game.is_command_post(v.seat)
        {
            self.close_command();
            return;
        }
        let axis = |plus: Key, minus: Key| {
            f32::from(u8::from(v.held.contains(&plus)))
                - f32::from(u8::from(v.held.contains(&minus)))
        };
        let step = v.rig.distance() * PAN_PER_DISTANCE * dt;
        let (right, ahead) = (axis(Key::KeyD, Key::KeyA), axis(Key::KeyW, Key::KeyS));
        let before = v.rig;
        v.rig.pan(right * step, ahead * step);
        let top = v.rig.focus().y.floor() as i32 + ABOVE;
        let ground = |p: Vec3| {
            let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
            self.game.surface_below(x, z, top, DEPTH)
        };
        // 还没载入的地方只会看到一片天：往外走时，注视点四周也得有地面才走得过去。
        let seat = Vec3::from_array(v.seat.map(|c| c as f32));
        let flat = |p: Vec3| (p.x - seat.x).abs().max((p.z - seat.z).abs());
        let focus = v.rig.focus();
        if flat(focus) > flat(before.focus())
            && [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z]
                .iter()
                .any(|d| ground(focus + *d * EDGE).is_none())
        {
            v.rig = before;
        }
        if let Some(y) = ground(v.rig.focus()) {
            v.rig.follow_ground(y as f32 + 1., dt * 6.);
        }
        self.game.watch_at(Some(v.rig.focus()));
        let reach = v.rig.distance() * 4. + 128.;
        v.hover = self
            .game
            .pick_far(v.rig.eye(), v.rig.ray(cursor, size), reach);
    }

    /// 指挥视角里的键盘。返回 `true` 表示这个键已经用掉。
    pub(super) fn command_key(&mut self, key: Key, down: bool, repeat: bool) -> bool {
        let Some(v) = &mut self.command.view else {
            return false;
        };
        // 全屏和截图照常走原来的处理。
        if matches!(key, Key::F11 | Key::F2) {
            return false;
        }
        self.command.swallow = true;
        if !down {
            v.held.remove(&key);
            return true;
        }
        v.held.insert(key);
        if repeat {
            return true;
        }
        match key {
            Key::Escape => self.close_command(),
            Key::KeyQ => v.rig.rotate(-std::f32::consts::FRAC_PI_8),
            Key::KeyE => v.rig.rotate(std::f32::consts::FRAC_PI_8),
            Key::KeyV => v.rig.toggle_top(),
            Key::Backspace | Key::Delete => {
                self.command.marks.pop();
                self.command.ground.pop();
            }
            other => self.command_order(other),
        }
        true
    }

    /// 指挥视角里的鼠标键：左键拖框，右键取消正在拖的框。
    pub(super) fn command_mouse(&mut self, button: MouseButton, down: bool) -> bool {
        let Some(v) = &mut self.command.view else {
            return false;
        };
        match (button, down) {
            (MouseButton::Left, true) => v.drag = v.hover,
            (MouseButton::Left, false) => {
                if let (Some(from), Some(to)) = (v.drag.take(), v.hover) {
                    let area = Area::drag([from[0], from[2]], [to[0], to[2]]);
                    let ground = outline(&self.game, area, v.rig.focus().y);
                    if self.command.marks.add(area) {
                        self.command.ground.push((from[1], ground));
                    } else {
                        self.push_notice(mw_ui::i18n::tr("desk.command.marks_full"));
                    }
                }
            }
            (MouseButton::Right, true) => v.drag = None,
            _ => {}
        }
        true
    }

    /// 指挥视角里的滚轮缩放。
    pub(super) fn command_wheel(&mut self, delta: MouseScrollDelta) {
        let up = wheel_up(delta);
        if let Some(v) = self.command.view.as_mut().filter(|_| up != 0.) {
            v.rig.zoom(up.signum() as i32);
        }
    }
}

/// 滚轮向上滚了多少，按行或像素，只看正负。
pub(super) fn wheel_up(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => y,
        MouseScrollDelta::PixelDelta(v) => v.y as f32,
    }
}
