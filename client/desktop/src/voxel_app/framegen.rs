//! 插帧的装配：按开关装卸生成器，按屏幕刷新率限真实帧，并说清楚现在有没有生效。

mod screen;
mod sweep;

use super::shaders::report;
use super::Play;
use mw_graphics::framegen::{
    Extrapolator, FrameGenerator, MetalFxInterpolator, Mode, Presented, State,
};
use mw_graphics::Renderer;
use mw_ui::settings::{FrameGenLive, UpscaleMethod};
use screen::{Plan, Screen};
use std::time::{Duration, Instant};
use sweep::Sweep;

/// 帧率多久更新一次。
const WINDOW: Duration = Duration::from_millis(500);

/// 一段时间里的计数差，换算成每秒几帧。
#[derive(Default)]
struct Rate {
    from: Option<(Instant, Presented)>,
    shown: Option<[f32; 2]>,
}

impl Rate {
    /// 记下当前计数，返回每秒的真实帧和送出帧；还没攒够时间时沿用上一次的。
    fn sample(&mut self, now: Instant, count: Presented) -> Option<[f32; 2]> {
        match self.from {
            // 计数变小说明重新装过。
            Some((at, was)) if count.real >= was.real => {
                let span = now - at;
                if span >= WINDOW {
                    let rate = |a: u64, b: u64| (a - b) as f32 / span.as_secs_f32();
                    let real = rate(count.real, was.real);
                    let made = rate(count.generated, was.generated);
                    self.shown = Some([real, real + made]);
                    self.from = Some((now, count));
                }
            }
            _ => {
                self.from = Some((now, count));
                self.shown = None;
            }
        }
        self.shown
    }
}

/// 插帧的运行状态，每次进入世界重新开始。
#[derive(Default)]
pub(super) struct Control {
    rate: Rate,
    screen: Screen,
    sweep: Option<Sweep>,
    hz: Option<u32>,
    /// 上次更新的时刻和那时的状况，隔一会儿才换，免得文字跳动。
    live: Option<(Instant, FrameGenLive)>,
}

/// 检查是否通过环境变量 `MW_METALFX_FRAMEGEN=1` 主动启用 macOS 26+ 原生 MetalFX 插帧。
fn wants_metalfx_framegen(val: Option<&str>) -> bool {
    matches!(val.map(str::trim), Some("1" | "true" | "TRUE"))
}

/// 按开关装上或撤掉插帧。已经装着就不动，免得改别的画质选项时画面断一下。
fn apply(on: bool, gpu: &mut Renderer) -> Result<(), String> {
    if !on {
        gpu.remove_frame_generator();
        return Ok(());
    }
    if gpu.generating() {
        return Ok(());
    }
    let prefer_fx = wants_metalfx_framegen(std::env::var("MW_METALFX_FRAMEGEN").ok().as_deref());
    gpu.set_frame_generator(|device| -> Box<dyn FrameGenerator> {
        if prefer_fx {
            match MetalFxInterpolator::new(device) {
                Ok(gen) => return Box::new(gen),
                Err(why) => report(&format!("MetalFX 插帧回退到外推：{why}")),
            }
        }
        Box::new(Extrapolator::new(device))
    })
}

impl Play {
    /// 现在要不要插帧：测试时临时改过的优先，否则看设置。
    pub(super) fn wants_generation(&self) -> bool {
        let u = &self.vui.ui.ui.settings.upscale;
        u.method() != UpscaleMethod::Ai && self.overlay.gen_test.wants(u.generating())
    }

    /// 装上或撤掉插帧。
    pub(super) fn apply_generation(&mut self) {
        if let Err(why) = apply(self.wants_generation(), &mut self.gpu) {
            self.stop_generating(&why);
        }
    }

    /// 每帧一次：出错时关掉，处理 F3+K，定下这一帧插不插，返回真实帧的上限（0 为不限）。
    pub(super) fn pace_generation(&mut self) -> u32 {
        let settings = &self.vui.ui.ui.settings;
        let (setting, user) = (settings.upscale.generating(), settings.fps_cap);
        if settings.upscale.method() == UpscaleMethod::Ai {
            self.overlay.gen_test.cancel_flip();
        } else if self.overlay.gen_test.apply_flip(setting) {
            self.apply_quality();
        }
        if let Some(why) = self.gpu.frame_generation_problem().map(str::to_owned) {
            self.stop_generating(&why);
        }
        self.generation.hz = self.generation.screen.hz(&self.window);
        let lock = self.overlay.gen_test.lock();
        if !self.gpu.generating() {
            self.show_live(None);
            return lock.unwrap_or(user);
        }
        let work = self.display.frame_ms.max(self.gpu.gpu_ms().unwrap_or(0.));
        let plan = match lock {
            Some(_) => Plan::Free,
            None => {
                let hz = self.generation.hz;
                self.generation.screen.plan(hz, 1000. / work.max(0.1))
            }
        };
        self.gpu.set_generation_mode(match plan {
            _ if lock.is_some() => Mode::Always,
            Plan::TooFew(_) | Plan::CaughtUp(_) => Mode::Paused,
            _ => Mode::Auto,
        });
        self.show_live(self.judge(plan, user));
        match (lock, plan) {
            (Some(lock), _) => lock,
            (None, Plan::Cap(cap)) if user == 0 || user > cap => cap,
            _ => user,
        }
    }

    fn judge(&self, plan: Plan, user: u32) -> Option<FrameGenLive> {
        let short = |hz: u32| hz.min(u32::from(u16::MAX)) as u16;
        Some(match (plan, self.gpu.generation_state()?) {
            (Plan::TooFew(hz), _) => FrameGenLive::Screen(short(hz)),
            (Plan::CaughtUp(hz), _) => FrameGenLive::CaughtUp(short(hz)),
            (_, State::Running) => FrameGenLive::Sending { real: 0, sent: 0 },
            (_, State::Slow) if (1..56).contains(&user) => FrameGenLive::Capped,
            (_, State::Slow) => FrameGenLive::Slow,
            (_, State::Struggling) => FrameGenLive::Struggling,
            (_, State::NoMotion) => FrameGenLive::NoMotion,
            (_, State::Starting | State::Paused) => FrameGenLive::Starting,
        })
    }

    /// 更新给设置页、左上角和 F3 看的状况。
    fn show_live(&mut self, live: Option<FrameGenLive>) {
        let now = Instant::now();
        let g = &mut self.generation;
        let count = self.gpu.presented();
        let rate = count.and_then(|count| g.rate.sample(now, count));
        let live = live.map(|live| match (live, rate) {
            (FrameGenLive::Sending { .. }, Some([real, sent])) => FrameGenLive::Sending {
                real: real.round() as u16,
                sent: sent.round() as u16,
            },
            (FrameGenLive::Sending { .. }, None) => FrameGenLive::Starting,
            _ => live,
        });
        let fresh = g.live.is_some_and(|(at, _)| now - at < WINDOW);
        if live.is_none() || !fresh {
            g.live = live.map(|l| (now, l));
        }
        self.vui.ui.ui.settings.upscale.live = g.live.map(|(_, l)| l);
    }

    /// 插帧用不了：关掉设置并告诉玩家，超分不动。
    fn stop_generating(&mut self, why: &str) {
        report(why);
        self.gpu.remove_frame_generator();
        self.overlay.gen_test.stop();
        self.vui.ui.ui.settings.upscale.generate = false;
        self.save_settings_now();
        self.set_notice(mw_ui::i18n::tr("desk.framegen.failed"));
    }

    /// 左上角的帧率：插帧开着时写明真实帧和送出帧，没生效就写原因；测试时一直显示。
    pub(super) fn fps_line(&self) -> Option<String> {
        use mw_ui::i18n::{tr, tr_args};
        let test = &self.overlay.gen_test;
        if !self.vui.ui.ui.settings.show_fps && !test.active() {
            return None;
        }
        let fps = format!("{:.0} FPS", self.display.fps());
        let line = match self.generation.live.map(|(_, l)| l) {
            None => fps,
            Some(live @ FrameGenLive::Sending { .. }) => live.text(),
            Some(live) => format!("{fps} · {}", live.text()),
        };
        if !test.active() {
            return Some(line);
        }
        let lock = test.lock().map(|fps| fps.to_string());
        let lock = lock.map_or(tr("desk.framegen.unlocked"), |fps| {
            tr_args("desk.framegen.locked", &[("fps", &fps)])
        });
        let on = tr(if self.wants_generation() {
            "settings.val.on"
        } else {
            "settings.val.off"
        });
        let args = [("line", line.as_str()), ("lock", &lock), ("on", &on)];
        Some(tr_args("desk.framegen.test", &args))
    }

    /// F3 里的一行：插帧状况、两种间隔和屏幕刷新率。
    pub(super) fn generation_line(&self) -> String {
        use mw_ui::i18n::{tr, tr_args};
        let live = self.generation.live.map(|(_, l)| l.text());
        let live = live.unwrap_or_else(|| tr("settings.val.off"));
        let mut parts = vec![tr_args("desk.hud.dbg_framegen", &[("live", &live)])];
        if let Some([a, b]) = self.gpu.presented_gaps() {
            let (a, b) = (format!("{a:.1}"), format!("{b:.1}"));
            let args = [("a", a.as_str()), ("b", &b)];
            parts.push(tr_args("desk.hud.dbg_framegen_gaps", &args));
        }
        if let Some(hz) = self.generation.hz {
            parts.push(tr_args("desk.hud.dbg_screen", &[("hz", &hz.to_string())]));
        }
        parts.push(tr(
            if self.vui.ui.ui.settings.upscale.method() == UpscaleMethod::Ai {
                "desk.hud.dbg_framegen_ai"
            } else {
                "desk.hud.dbg_framegen_keys"
            },
        ));
        parts.join(" · ")
    }

    /// 试玩场景：直接开着插帧，锁好真实帧，匀速平移。
    #[cfg(feature = "trials")]
    pub(super) fn demo_generation(&mut self) {
        let hz = self.generation.screen.hz(&self.window);
        self.overlay.gen_test.demo(hz);
        self.generation.sweep = Some(Sweep::new(self.game.player().body.pos.x));
        self.apply_quality();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_come_from_the_difference_and_restart_with_the_counter() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let count = |real, generated| Presented { real, generated };
        let mut r = Rate::default();
        assert_eq!(r.sample(at(0), count(100, 40)), None);
        assert_eq!(r.sample(at(100), count(106, 46)), None);
        assert_eq!(r.sample(at(500), count(130, 65)), Some([60., 110.]));
        assert_eq!(r.sample(at(600), count(136, 71)), Some([60., 110.]));
        assert_eq!(r.sample(at(700), count(2, 0)), None, "重新装过");
    }

    #[test]
    fn metalfx_framegen_env_opt_in() {
        assert!(!wants_metalfx_framegen(None));
        assert!(!wants_metalfx_framegen(Some("0")));
        assert!(wants_metalfx_framegen(Some("1")));
        assert!(wants_metalfx_framegen(Some("true")));
    }
}
