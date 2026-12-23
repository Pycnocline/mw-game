//! 窗口循环：先是标题主菜单，从菜单进入一局游戏，游戏里可返回标题。
use crate::{overlay::Overlay, probe::timed, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
pub(crate) use pacing::{cover_from_env, BUSHY_CHUNKS};
use shell::Shell;
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Instant};
use winit::{event_loop::ActiveEventLoop, keyboard::KeyCode as Key, window::Window};

mod auto_scale;
mod backdrop;
mod background;
pub(crate) mod binds;
mod command;
mod cursor;
mod dash;
mod debug_hud;
mod events;
mod flow;
mod flow_pad;
mod framegen;
mod gamepad;
mod hand;
mod input;
mod keymap_file;
mod life;
mod lifecycle;
mod loading;
mod lookat;
mod open;
mod pacer;
mod pacing;
mod perf;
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
mod speed_dial;
mod status;
mod title;
mod touch;
mod trial;
mod ui_actions;

pub(crate) struct Play {
    pub(crate) window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    world: Option<PathBuf>,
    pub(crate) game: VoxelGame,
    pub(crate) vui: VoxelUi,
    notices: mw_ui::NoticeQueue,
    keys: HashSet<Key>,
    last: Instant,
    pacer: pacer::Pacer,
    display: snapshot::Display,
    present: String,
    shaders: shaders::Shaders,
    generation: framegen::Control,
    weather: view::WeatherView,
    pub(crate) particles: crate::particles::ParticleHost,
    moving: crate::moving::Moving,
    hand: crate::hand::Hand,
    start: Instant,
    pub(crate) locked: bool,
    mouse: Vec2,
    scroll: i32,
    slot: Option<usize>,
    attack: bool,
    /// 下一帧截图；中键则在下一帧选取准星对着的东西。
    shot: bool,
    pick: bool,
    using: bool,
    use_pressed: bool,
    holding: String,
    pub(crate) overlay: Overlay,
    pub(crate) cursor_state: cursor::CursorState,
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
    /// 离开后去性能测试页而不是标题。
    perf: bool,
    pad: gamepad::GamepadInput,
    touch: touch::Touch,
    pad_ui: Vec<mw_ui::UiEvent>,
    peers: players::Peers,
    pub(crate) net: Option<mw_net::NetSession>,
    remote_inv: remote_inv::RemoteInv,
    last_loaded_sync: Instant,
    thread_auto: bool,
    ready: Option<snapshot::Snapshot>,
    pub(crate) immediate: bool,
    /// 指挥台俯视视角。
    command: command::Command,
}

impl Play {
    fn into_shell(mut self) -> Shell {
        let backdrop =
            backdrop::backdrop_for_game(&self.game, self.overlay.view, self.command.camera());
        backdrop::clear_world_residuals(&mut self.gpu);
        // 插帧测试不带出这个世界。
        self.overlay.gen_test.stop();
        self.apply_quality();
        crate::global_light::forget_flip();
        self.invalidate_snapshot();
        Shell {
            window: self.window,
            gui: self.gui,
            gpu: self.gpu,
            pacer: self.pacer,
            backdrop: Some(backdrop),
        }
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        // 看不见时由后台节拍推进，重绘链在这里断开。
        let size = self.window.inner_size();
        if self.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        crate::trace::begin(now, self.pacer.background());
        let dt = self.catch_up(now, self.pacer.background())?;
        self.poll_remote();
        let input = self.sample(dt);
        self.sweep(&input, dt);
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.overlay.sync_permissions(&mut self.game, creative);
        self.overlay.run_web_orders(&mut self.game);
        let (mut out, displayed, defer) = self.update_frame(&input, dt)?;
        self.forward_remote_edit();
        self.do_pick(&out);
        self.try_open_command(input.use_pressed && !input.movement.sneak, &out);
        self.tick_command(dt, &out);
        self.tick_crew(dt);
        crate::top_effects::sync(&mut self.gpu, &self.game);
        self.tell_light_flip();
        view::upload(&mut self.gpu, &mut self.game, &mut out);
        self.on_life(&out, dt);
        self.particles
            .update(&mut self.gpu, &self.game, &out.fx_events, dt);
        crate::agent::scene::record_fx_events(self.game.global_time_ms(), &out.fx_events);
        self.holding = out.holding.clone();
        self.notices.extend(out.notices.drain(..), now);
        self.show_save_notices(std::mem::take(&mut out.save_notices));
        let seconds = (now - self.start).as_secs_f32();
        self.overlay
            .update(&self.game, dt, seconds as f64, self.vui.ui.paused());
        self.gpu.time_of_day = self.overlay.clock.fraction();
        self.hold_weather();
        self.weather
            .update(&mut self.gpu, &self.game, out.camera.eye, dt);
        let stats = self.game.stats();
        self.sync_overlay();
        self.update_goal();
        let notice = self.notice_line(now);
        self.update_look(&out, input.movement.sneak);
        let cargo = self.cargo_marks();
        let raw = self.egui_input();
        let camera = self.camera_view(&out);
        self.update_hand(&out, &input, camera, dt);
        let perf = (
            self.present.as_str(),
            self.display.frame_ms,
            self.gpu.gpu_ms(),
        );
        let mut hud = status::hud_info(&self.game, &self.vui.ui, notice.as_deref(), perf);
        self.finish_hud(&mut hud, &out);
        let (marks, [eye, forward, up]) = (self.frame_marks(&out, cargo), self.camera_view(&out));
        view::set_submerged(&mut self.gpu, &self.game, eye);
        view::set_spectacles(&mut self.gpu, &self.game, dt);
        let ctx = self.gui.egui_ctx().clone();
        if !self.pad_ui.is_empty() {
            self.vui.ui.push_events(self.pad_ui.drain(..));
        }
        let frame = Frame {
            eye: eye.into(),
            forward,
            up,
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: self.fov(out.camera.fov_scale),
            far: self.far(),
        };
        let mut people = self.people(&out, input.use_pressed);
        let (others, avatars) = self.peers.visible(&self.game, eye);
        people.seen.extend(others);
        self.moving.people = people;
        self.moving
            .draw(&mut self.gpu, &mut self.game, &out.actors, &frame);
        if !self.command.active() {
            self.gpu.add_turned(&view::space_marks(&self.game));
            view::set_crack(&mut self.gpu, &out, &self.game);
        } else {
            view::clear_crack(&mut self.gpu);
        }
        self.overlay.peek.apply(&mut self.gpu);
        let (overlay, command) = (&self.overlay, &self.command);
        let touch = (!self.vui.ui.open() && !overlay.captures()).then_some(&self.touch);
        let cut = self.game.cutaway();
        let keeps = self.game.keeps_sites();
        let full = timed("ui", || {
            self.vui.run(&mut self.game, &ctx, raw, &|c| {
                mw_graphics::players::draw_names(c, &frame, &avatars);
                overlay.draw(c, &hud);
                Self::command_panel(command, cut, keeps, c);
                touch.inspect(|t| t.draw(c));
            })
        });
        self.forward_remote_inventory(dt);
        let deferred =
            defer && self.may_defer() && !out.vitals.dead && self.display.same_target(out.target);
        let mut agent_shot = None;
        if deferred {
            self.ready = Some(snapshot::Snapshot { frame, marks, full });
        } else {
            let shot = self.shot_path();
            let pre = shot.as_deref().map(crate::agent::stamp_shot);
            let frame = Frame {
                moving: &marks,
                ..frame
            };
            let draw_res = timed("render", || {
                self.gpu.draw(&frame, &ctx, full, shot.as_deref())
            });
            if let Err(ref e) = draw_res {
                if let (Some(path), Some(pre)) = (shot.as_deref(), pre.as_ref()) {
                    crate::agent::after_shot_draw(path, pre, &Err(e.clone()));
                }
            }
            draw_res?;
            agent_shot = shot.zip(pre);
            self.export_gpu();
        }
        self.report_shots();
        if let Some((path, pre)) = agent_shot {
            crate::agent::after_shot_draw(&path, &pre, &Ok(()));
        }
        crate::agent::poll_shot_timeout();
        let traffic = self.net.as_ref().and_then(mw_net::NetSession::traffic);
        crate::probe::gauges(stats.loaded, stats.live_meshes, &self.gpu, traffic);
        let priming = deferred && !displayed;
        if self
            .display
            .record(now, Instant::now(), out.target, priming)
        {
            crate::probe::draw_times(self.gpu.draw_times());
            #[cfg(feature = "lab")]
            crate::lab::frame(&mut self.vui.ui.ui);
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
}
pub use shell::run;
pub(crate) use status::hud_info;
