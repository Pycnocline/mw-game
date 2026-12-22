//! 窗口循环：先是标题主菜单，从菜单进入一局游戏，游戏里可返回标题。

use crate::{overlay::Overlay, probe::timed, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use shell::Shell;
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Instant};
use winit::{
    event::{ElementState, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::KeyCode as Key,
    window::Window,
};

mod background;
mod binds;
mod command;
mod debug_hud;
mod flow;
mod flow_pad;
mod gamepad;
mod input;
mod keymap_file;
mod life;
mod lookat;
mod open;
mod pacer;
mod pacing;
mod pick;
mod players;
mod quick;
mod remote;
mod remote_chat;
mod remote_inv;
mod remote_life;
mod save;
mod seed;
mod shaders;
pub(crate) mod shell;
mod shot;
mod snapshot;
mod status;
mod title;

struct Play {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    world: Option<PathBuf>,
    game: VoxelGame,
    vui: VoxelUi,
    notices: mw_ui::NoticeQueue,
    keys: HashSet<Key>,
    last: Instant,
    pacer: pacer::Pacer,
    display: snapshot::Display,
    present: String,
    shaders: shaders::Shaders,
    weather: view::WeatherView,
    start: Instant,
    locked: bool,
    mouse: Vec2,
    scroll: i32,
    slot: Option<usize>,
    attack: bool,
    /// 下一帧截图。
    shot: bool,
    /// 中键：下一帧选取准星对着的东西。
    pick: bool,
    using: bool,
    use_pressed: bool,
    holding: String,
    overlay: Overlay,
    /// 叠加界面（聊天、地图）正占着鼠标。
    free: bool,
    ime: bool,
    sprint_tap: bool,
    /// 准星指着的东西，交互菜单用。
    looked_at: Option<quick::Looked>,
    /// 扩展登记的动作与订阅。
    extensions: mw_keymap::Extensions,
    /// 交互菜单打开时指着的物品。
    interact_item: Option<mw_items::ItemId>,
    /// 按着的修饰键与按下时的翻译结果，和疾跑绑定无关（Ctrl+Q 整组丢弃用）。
    input: binds::InputState,
    /// 输入法正在组字：这时的回车、方向键属于输入法，不能提交命令。
    preedit: bool,
    cursor: (f32, f32),
    left_down: bool,
    /// 玩家选了“返回标题”，窗口循环收到后换回标题界面。
    leave: bool,
    pad: gamepad::GamepadInput,
    pad_ui: Vec<mw_ui::UiEvent>,
    peers: players::Peers,
    net: Option<mw_net::NetSession>,
    remote_inv: remote_inv::RemoteInv,
    last_loaded_sync: Instant,
    thread_auto: bool,
    ready: Option<snapshot::Snapshot>,
    immediate: bool,
    /// 指挥台俯视视角。
    command: command::Command,
}

impl Play {
    fn into_shell(mut self) -> Shell {
        self.invalidate_snapshot();
        Shell {
            window: self.window,
            gui: self.gui,
            gpu: self.gpu,
            pacer: self.pacer,
        }
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        // 看不见时由后台节拍推进，重绘链在这里断开。
        let size = self.window.inner_size();
        if self.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        let dt = self.catch_up(now, self.pacer.background())?;
        self.poll_remote();
        let input = self.sample(dt);
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.overlay.sync_permissions(&mut self.game, creative);
        self.overlay.run_web_orders(&mut self.game);
        let (mut out, displayed, defer) = self.update_frame(&input, dt)?;
        self.forward_remote_edit();
        self.do_pick(&out);
        self.try_open_command(input.use_pressed && !input.movement.sneak, &out);
        self.tick_command(dt, &out);
        self.tick_crew(dt);
        #[cfg(feature = "lab")]
        crate::lab::chunks(&out, &self.game);
        view::upload(&mut self.gpu, &mut out);
        self.on_life(&out, dt);
        self.holding = out.holding.clone();
        self.notices.extend(out.notices.drain(..), now);
        self.show_save_notices(std::mem::take(&mut out.save_notices));
        let seconds = (now - self.start).as_secs_f32();
        self.overlay
            .update(&self.game, dt, seconds as f64, self.vui.ui.paused());
        self.gpu.time_of_day = self.overlay.clock.fraction();
        self.weather
            .update(&mut self.gpu, &self.game, out.camera.eye, dt);
        let stats = self.game.stats();
        self.sync_overlay();
        self.update_goal();
        let notice = self.notices.current(now).map(str::to_owned);
        self.update_look(&out, input.movement.sneak);
        let cargo = self.cargo_marks();
        let perf = (
            self.present.as_str(),
            self.display.frame_ms,
            self.gpu.gpu_ms(),
        );
        let mut hud = status::hud_info(&self.game, &self.vui.ui, notice.as_deref(), perf);
        self.finish_hud(&mut hud, &out);
        let (marks, (eye, forward)) = (self.frame_marks(&out, cargo), self.camera_view(&out));
        view::set_drops(&mut self.gpu, &self.game, &out.actors);
        let ctx = self.gui.egui_ctx().clone();
        let mut raw = self.gui.take_egui_input(&self.window);
        if self.overlay.take_swallow() | self.command.take_swallow() {
            raw.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Ime(_)
                )
            });
        }
        if !self.pad_ui.is_empty() {
            self.vui.ui.push_events(self.pad_ui.drain(..));
        }
        let frame = Frame {
            eye,
            forward,
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: self.fov(out.camera.fov_scale),
            far: self.far(),
        };
        let avatars = self.peers.avatars(&self.game, eye);
        self.gpu.set_players(&avatars);
        let (overlay, command) = (&self.overlay, &self.command);
        let full = timed("ui", || {
            self.vui.run(&mut self.game, &ctx, raw, &|c| {
                mw_graphics::players::draw_names(c, &frame, &avatars);
                overlay.draw(c, &hud);
                Self::command_panel(command, c);
            })
        });
        self.forward_remote_inventory(dt);
        let deferred =
            defer && self.may_defer() && !out.vitals.dead && self.display.same_target(out.target);
        if deferred {
            self.ready = Some(snapshot::Snapshot { frame, marks, full });
        } else {
            let shot = self.shot_path();
            let frame = Frame {
                moving: &marks,
                ..frame
            };
            timed("render", || {
                self.gpu.draw(&frame, &ctx, full, shot.as_deref())
            })?;
            self.export_gpu();
        }
        self.report_shots();
        crate::probe::gauges(stats.loaded, stats.live_meshes, &self.gpu);
        let priming = deferred && !displayed;
        if self
            .display
            .record(now, Instant::now(), out.target, priming)
        {
            crate::probe::draw_times(self.gpu.draw_times());
            #[cfg(feature = "lab")]
            crate::lab::frame(&mut self.vui.ui.ui, &self.gpu);
            crate::probe::frame();
        }
        for action in self.vui.take_actions() {
            self.ui_action(events, action);
        }
        self.serve_keymap_request();
        if let Some(action) = self.overlay.take_net_action() {
            self.handle_net_action(action);
        }
        // 首次填充只申请下一次重绘；上一份画面还没展示，不能再等一个限帧周期。
        self.watch_quality();
        if !priming {
            timed("pace", || self.limit_rate());
        }
        self.window.request_redraw();
        Ok(())
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let _ = self.gui.on_window_event(&self.window, &event);
        // 持续移动且目标不变时可延迟展示。转头和交互边沿需要当帧呈现。
        if matches!(&event, WindowEvent::KeyboardInput { event, .. } if !event.repeat)
            || matches!(
                event,
                WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::Ime(_)
                    | WindowEvent::Focused(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::Resized(_)
            )
        {
            self.immediate = true;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.save_on_exit();
                events.exit()
            }
            WindowEvent::Focused(focused) => self.on_focus(focused),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.gpu.resize(size.into());
                self.apply_quality();
            }
            WindowEvent::RedrawRequested => self.draw(events)?,
            WindowEvent::KeyboardInput { event, .. } => self.keyboard(event),
            WindowEvent::Ime(ime) => self.ime_event(ime),
            WindowEvent::CursorMoved { position, .. } => self.cursor_moved(position),
            WindowEvent::MouseInput { button, state, .. } => {
                self.mouse_button(button, state == ElementState::Pressed)
            }
            WindowEvent::MouseWheel { delta, .. } if self.overlay.map.open => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(v) => v.y as f32,
                };
                self.overlay.map.zoom(y.signum() as i32);
            }
            WindowEvent::MouseWheel { delta, .. } if self.command.active() => {
                self.command_wheel(delta)
            }
            WindowEvent::MouseWheel { delta, .. } if self.locked => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(v) => v.y as f32,
                };
                self.scroll -= y.signum() as i32;
            }
            _ => {}
        }
        Ok(())
    }
}

pub(crate) use pacing::{cover_from_env, BUSHY_CHUNKS};
pub use shell::run;
pub(crate) use status::hud_info;
