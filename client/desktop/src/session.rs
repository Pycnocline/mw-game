use crate::{
    gameui::GameUi,
    hold::Hold,
    hud::{Action, Hud, Panel, Status},
    runtime::Scene,
    storage,
};
use glam::Vec3;
use mw_graphics::Renderer;
use mw_scene::world::{Motion, World};
use std::{
    cell::RefCell,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

/// 每帧在 egui 上下文里画界面的回调。
pub type ScreenFn = Box<dyn FnMut(&egui::Context)>;

pub struct Session {
    pub world: World,
    pub panel: Panel,
    pub locked: bool,
    pub hold: Hold,
    hud: Hud,
    scene: Scene,
    paused: bool,
    speed: u32,
    toast: (String, Instant),
    previous: Vec3,
    fraction: f64,
    production_ns: u128,
    seconds: f32,
    /// 物品界面：在演示界面之后画，铺在它上面。
    pub overlay: Option<ScreenFn>,
    /// 物品界面与玩家背包。有它时放置和拆除走生存规则，选中格取自快捷栏。
    pub game: Option<Rc<RefCell<GameUi>>>,
    /// 物品界面的暂停菜单打开时为真，规则与原菜单一致。
    pub frozen: bool,
}

impl Session {
    pub fn new(serial: bool) -> Self {
        let world = World::new(true);
        let scene = Scene::new(&world, serial);
        Self {
            scene,
            hud: Hud::default(),
            panel: Panel::Play,
            locked: false,
            hold: Hold::default(),
            paused: false,
            speed: 5,
            toast: (String::new(), Instant::now()),
            previous: world.eye,
            world,
            fraction: 0.,
            production_ns: 0,
            seconds: 0.,
            overlay: None,
            game: None,
            frozen: false,
        }
    }
    pub fn tell(&mut self, message: impl Into<String>) {
        self.toast = (message.into(), Instant::now() + Duration::from_secs(3));
    }
    pub fn edit(&mut self, remove: bool) {
        let result = match &self.game {
            Some(game) => game.borrow_mut().edit(&mut self.world, remove),
            None => Err("没有可用的背包".into()),
        };
        if let Err(e) = result {
            self.tell(e);
        }
    }

    pub fn tick(&mut self, elapsed: Duration, input: Motion) {
        if self.frozen || matches!(self.panel, Panel::Menu | Panel::Help) {
            return;
        }
        if self.panel == Panel::Play {
            self.fraction += elapsed.as_secs_f64().min(0.15) * 120.;
            while self.fraction >= 1. {
                self.previous = self.world.eye;
                self.world.step(input, 1. / 120.);
                self.fraction -= 1.;
            }
        }
        if self.panel == Panel::Play && self.locked {
            let dt = elapsed.as_secs_f32().min(0.15);
            for remove in self.hold.update(&self.world, dt) {
                self.edit(remove);
            }
        } else {
            self.hold.clear();
        }
        if !self.paused {
            self.seconds += elapsed.as_secs_f32();
            self.production_ns += elapsed.as_nanos() * self.speed as u128;
            let ms = self.production_ns / 1_000_000;
            self.production_ns %= 1_000_000;
            self.world.advance(ms.min(u32::MAX as u128) as u32);
        }
    }

    pub fn render(
        &mut self,
        gpu: &mut Renderer,
        ctx: &egui::Context,
        input: egui::RawInput,
        path: Option<&Path>,
    ) -> Result<(Option<Action>, egui::PlatformOutput), String> {
        let target = self.world.target();
        let view = self.world.view();
        let status = Status {
            panel: self.panel,
            view: &view,
            paused: self.paused,
            power: self.world.power,
            speed: self.speed,
            flying: self.world.flying,
            target: target.and_then(|p| self.world.blocks.get(&p).copied()),
            toast: if Instant::now() < self.toast.1 {
                &self.toast.0
            } else {
                ""
            },
            locked: self.locked,
        };
        let mut action = None;
        let mut out = ctx.run(input, |ui| {
            action = self.hud.draw(ui, &status);
            if let Some(draw) = &mut self.overlay {
                draw(ui);
            }
        });
        let platform = std::mem::take(&mut out.platform_output);
        let eye = self.previous.lerp(self.world.eye, self.fraction as f32);
        let frame = self.scene.frame(
            &self.world,
            &view,
            eye,
            self.seconds,
            target.filter(|_| self.locked && self.panel == Panel::Play),
            self.hold.crack,
        );
        gpu.draw(&frame, ctx, out, path)?;
        Ok((action, platform))
    }

    pub fn apply(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Open(panel) => self.panel = panel,
            Action::CycleSpeed => {
                self.speed = match self.speed {
                    1 => 5,
                    5 => 20,
                    20 => 60,
                    _ => 1,
                }
            }
            Action::TogglePause => self.paused = !self.paused,
            Action::TogglePower => self.world.toggle_power()?,
            Action::Save => {
                storage::save(&self.world)?;
                if let Some(game) = &self.game {
                    storage::save_player(&game.borrow().snapshot())?;
                }
                self.tell("进度已保存");
            }
            Action::Load | Action::New(_) => {
                self.world = if let Action::New(preset) = action {
                    World::new(preset)
                } else {
                    storage::load()?
                };
                if let Some(game) = &self.game {
                    let mut game = game.borrow_mut();
                    match (action, storage::load_player()) {
                        (Action::Load, Some(text)) => game.restore(&text)?,
                        _ => game.reset(),
                    }
                }
                self.panel = Panel::Play;
                self.previous = self.world.eye;
                self.fraction = 0.;
                self.production_ns = 0;
                self.seconds = 0.;
                self.paused = false;
                self.speed = 5;
                self.hud = Hud::default();
                self.tell(if action == Action::Load {
                    "进度已恢复"
                } else {
                    "新工场已就绪"
                });
            }
            Action::Home => {
                self.world.home();
                self.previous = self.world.eye;
                self.panel = Panel::Play;
            }
            Action::Command(op, n) => {
                self.world.command(op, n)?;
                self.tell(match op {
                    "order" => "订单已提交",
                    "cancel" => "未开工部分已取消，已开工批次将继续入库",
                    "supply" => "原料已补充",
                    _ => "已领取成品",
                });
            }
            Action::Quit => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_frame_rates_and_skipped_observations_preserve_production() {
        let run = |hz: u64, observe: bool| {
            let mut session = Session::new(true);
            let mut last = 0;
            for n in 1..=hz * 3 {
                let until = n * 1_000_000_000 / hz;
                session.tick(Duration::from_nanos(until - last), Motion::default());
                last = until;
                if n == hz {
                    session.apply(Action::TogglePower).unwrap();
                }
                if n == hz * 2 {
                    session.apply(Action::TogglePower).unwrap();
                }
                if observe && (n < hz || n > hz * 2) {
                    let w = &session.world;
                    session
                        .scene
                        .frame(w, &w.view(), w.eye, session.seconds, w.target(), None);
                }
            }
            session.world.view()
        };
        let reference = run(1, false);
        assert_eq!(reference["now_ms"], 400_000);
        for hz in [30, 60, 144] {
            assert_eq!(run(hz, true), reference);
        }
    }

    #[test]
    fn menu_freezes_but_order_book_runs_and_can_pause() {
        let mut s = Session::new(true);
        let start = s.world.view();
        let second = Duration::from_secs(1);
        s.apply(Action::Open(Panel::Menu)).unwrap();
        s.tick(second, Motion::default());
        assert_eq!(s.world.view(), start);
        s.apply(Action::Open(Panel::Orders)).unwrap();
        s.tick(second, Motion::default());
        assert_eq!(s.world.view()["now_ms"], 390_000);
        s.apply(Action::TogglePause).unwrap();
        s.tick(second, Motion::default());
        assert_eq!(s.world.view()["now_ms"], 390_000);
    }
}
