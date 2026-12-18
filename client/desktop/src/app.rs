use crate::{
    hud::{Action, Panel},
    storage, Session,
};
use mw_graphics::Renderer;
use mw_scene::world::{Motion, SLOTS};
use std::{collections::HashSet, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode as Key, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

struct Game {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    keys: HashSet<Key>,
    last: Instant,
    focused: bool,
    session: Session,
}

impl Game {
    fn open(events: &ActiveEventLoop, serial: bool, compat: bool) -> Result<Self, String> {
        let attrs = Window::default_attributes()
            .with_title("MW · 海岬工场")
            .with_inner_size(LogicalSize::new(1280., 800.))
            .with_min_inner_size(LogicalSize::new(960., 600.));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let gpu = Renderer::window(window.clone(), window.inner_size().into(), compat)?;
        let ctx = egui::Context::default();
        storage::fonts(&ctx);
        let gui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let session = Session::new(serial);
        window.request_redraw();
        Ok(Self {
            window,
            gpu,
            gui,
            session,
            keys: HashSet::new(),
            last: Instant::now(),
            focused: true,
        })
    }

    fn grab(&mut self, on: bool) {
        self.keys.clear();
        self.session.locked = if on && self.focused {
            let result = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
            if result.is_err() {
                self.session.tell("请点击窗口后重试");
            }
            result.is_ok()
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            false
        };
        self.window.set_cursor_visible(!self.session.locked);
    }

    fn act(&mut self, events: &ActiveEventLoop, action: Action) {
        if action == Action::Quit {
            events.exit();
            return;
        }
        let panel = self.session.panel;
        if let Err(e) = self.session.apply(action) {
            self.session.tell(e);
        }
        if self.session.panel != panel {
            self.last = Instant::now();
            self.grab(self.session.panel == Panel::Play);
        }
    }

    fn key(&mut self, events: &ActiveEventLoop, key: Key) {
        use Key::*;
        let current = self.session.panel;
        let digits = [
            Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
        ];
        let action = match key {
            Escape if current == Panel::Play => Action::Open(Panel::Menu),
            Escape => Action::Open(Panel::Play),
            KeyO | KeyE if current == Panel::Orders => Action::Open(Panel::Play),
            KeyH if current == Panel::Help => Action::Open(Panel::Play),
            _ if current != Panel::Play => return,
            KeyO | KeyE => Action::Open(Panel::Orders),
            KeyH => Action::Open(Panel::Help),
            KeyP => Action::TogglePause,
            KeyG => Action::TogglePower,
            KeyT => Action::CycleSpeed,
            KeyR => Action::Home,
            KeyK => Action::Save,
            KeyF => {
                self.session.world.flying = !self.session.world.flying;
                return;
            }
            KeyZ => {
                if let Err(e) = self.session.world.undo() {
                    self.session.tell(e);
                }
                return;
            }
            _ => {
                if let Some(i) = digits.iter().position(|&k| k == key) {
                    self.session.selected = i;
                }
                return;
            }
        };
        self.act(events, action);
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        use Key::*;
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        if self.focused {
            let held = |k| self.keys.contains(&k);
            let axis = |a, b| i8::from(held(a)) as f32 - i8::from(held(b)) as f32;
            let input = Motion {
                forward: axis(KeyW, KeyS),
                right: axis(KeyD, KeyA),
                jump: held(Space),
                sprint: held(ControlLeft) || held(ControlRight),
                sneak: held(ShiftLeft) || held(ShiftRight),
            };
            self.session.tick(now - self.last, input);
        }
        self.last = now;
        let input = self.gui.take_egui_input(&self.window);
        let (action, output) =
            self.session
                .render(&mut self.gpu, self.gui.egui_ctx(), input, None)?;
        if !self.session.locked {
            self.gui.handle_platform_output(&self.window, output);
        }
        if let Some(a) = action {
            self.act(events, a);
        }
        if self.focused {
            self.window.request_redraw();
        }
        Ok(())
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let _ = self.gui.on_window_event(&self.window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.session.hold.clear();
                self.last = Instant::now();
                if !focused {
                    self.grab(false);
                }
                self.window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    self.gpu.resize(size.into());
                    self.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.draw(events)?,
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if self.focused => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state.is_pressed() {
                        if !event.repeat {
                            self.keys.insert(k);
                            self.key(events, k);
                        }
                    } else {
                        self.keys.remove(&k);
                    }
                }
            }
            WindowEvent::MouseInput { button, state, .. }
                if self.focused && state.is_pressed() && self.session.panel == Panel::Play =>
            {
                if !self.session.locked {
                    self.grab(true);
                } else if matches!(button, MouseButton::Left | MouseButton::Right) {
                    self.session.hold.button(button == MouseButton::Left, true);
                }
            }
            WindowEvent::MouseInput { button, state, .. } if !state.is_pressed() => {
                self.session.hold.button(button == MouseButton::Left, false);
            }
            WindowEvent::MouseWheel { delta, .. } if self.session.locked => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(v) => v.y as f32,
                };
                if y != 0. {
                    let i = self.session.selected as i32 - y.signum() as i32;
                    self.session.selected = i.rem_euclid(SLOTS.len() as i32) as usize;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

struct App {
    game: Option<Game>,
    error: Option<String>,
    serial: bool,
    compat: bool,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.game.is_none() {
            match Game::open(events, self.serial, self.compat) {
                Ok(game) => self.game = Some(game),
                Err(e) => {
                    self.error = Some(e);
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(game) = &mut self.game {
            if let Err(e) = game.event(events, event) {
                self.error = Some(e);
                events.exit();
            }
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let Some(game) = &mut self.game {
            if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
                if game.session.locked {
                    game.session.world.look(x as f32, y as f32);
                }
            }
        }
    }
}

pub fn run(serial: bool, compat: bool) -> Result<(), String> {
    let mut app = App {
        game: None,
        error: None,
        serial,
        compat,
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}
