//! 窗口看不见时不画，只让工厂、生物、存档和联机照常走。

use super::{
    pacer::Pacer,
    shell::{App, Scene},
    Instant, Play,
};
use std::time::Duration;
use winit::{
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow},
    window::Window,
};

/// 模拟单步的时长上限，与可见时一致。
const STEP: Duration = Duration::from_millis(100);
/// 一次节拍最多补这么久：系统休眠醒来后不快进。
const CATCH_UP: Duration = Duration::from_secs(2);

/// 把过去的时间切成不超过单步上限的若干等份。
fn steps(elapsed: Duration) -> (u32, Duration) {
    let total = elapsed.min(CATCH_UP);
    let count = total.as_nanos().div_ceil(STEP.as_nanos()).max(1) as u32;
    (count, total / count)
}

impl App {
    fn pacer(&mut self) -> Option<(&mut Pacer, &Window)> {
        match &mut self.scene {
            Some(Scene::Play(p)) => Some((&mut p.pacer, &p.window)),
            Some(Scene::Title(t)) => Some(t.pacer()),
            Some(Scene::Loading(l)) => Some(l.pacer()),
            Some(Scene::Perf(p)) => Some(p.pacer()),
            None => None,
        }
    }

    pub(super) fn track_window(&mut self, event: &WindowEvent) {
        let Some((pacer, window)) = self.pacer() else {
            return;
        };
        pacer.on_event(event);
        let changes = matches!(
            event,
            WindowEvent::Occluded(_) | WindowEvent::Focused(_) | WindowEvent::Resized(_)
        );
        if changes && pacer.refresh(window) {
            window.request_redraw();
        }
    }

    /// 事件处理完、准备睡眠前：看不见时按节拍推进游戏。
    pub(super) fn idle(&mut self, events: &ActiveEventLoop) {
        if self.asleep {
            events.set_control_flow(ControlFlow::Wait);
            return;
        }
        let mut flow = ControlFlow::Wait;
        let mut due = false;
        if let Some((pacer, window)) = self.pacer() {
            // 最小化不一定在焦点事件之前生效，失焦期间补查；前台不查，省一次系统往返。
            if pacer.background() && pacer.refresh(window) {
                window.request_redraw();
            }
            if pacer.hidden() {
                due = pacer.tick_due(Instant::now());
                flow = ControlFlow::WaitUntil(pacer.next_tick());
            } else if pacer.background() || crate::agent::active() {
                flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(50));
            }
        }
        events.set_control_flow(flow);
        if crate::agent::active() {
            self.pump_agent(events);
        }
        if let (true, Some(Scene::Play(play))) = (due, &mut self.scene) {
            if let Err(e) = play.background_tick(events) {
                self.fail(events, e);
            }
        } else if let (true, Some(Scene::Loading(_))) = (due, &mut self.scene) {
            if let Some(Scene::Loading(mut loading)) = self.scene.take() {
                match loading.poll_background() {
                    Some(outcome) => self.finish_loading(events, loading, outcome),
                    None => self.scene = Some(Scene::Loading(loading)),
                }
            }
        }
    }
}

impl Play {
    /// 一拍后台推进。计时器被系统放慢时按实际经过的时间分步补齐。
    pub(super) fn background_tick(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let now = Instant::now();
        crate::trace::hidden();
        let dt = self.catch_up(now, true)?;
        self.advance_unseen(dt, now)?;
        self.report_shots();
        for action in self.vui.take_actions() {
            self.ui_action(events, action);
        }
        // 网格上传要提交一次，否则暂存区一直堆着。
        self.gpu.flush();
        Ok(())
    }

    /// 返回这一帧该推进的时长。失焦时超过单步上限的部分先在这里分步补齐：
    /// 有的系统不报告最小化，只是让取帧阻塞很久。前台仍按单步上限截断。
    pub(super) fn catch_up(&mut self, now: Instant, background: bool) -> Result<f32, String> {
        let elapsed = now - self.last;
        self.last = now;
        if !background {
            return Ok(elapsed.min(STEP).as_secs_f32());
        }
        let (count, dt) = steps(elapsed);
        for _ in 1..count {
            self.advance_unseen(dt.as_secs_f32(), now)?;
        }
        Ok(dt.as_secs_f32())
    }

    /// 与 `draw` 里推进世界的部分相同，去掉取景、界面和绘制。
    fn advance_unseen(&mut self, dt: f32, now: Instant) -> Result<(), String> {
        self.poll_remote();
        let input = self.sample(dt);
        self.pad_ui.clear();
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.overlay.sync_permissions(&mut self.game, creative);
        self.overlay.run_web_orders(&mut self.game);
        self.immediate = true;
        let (mut out, ..) = self.update_frame(&input, dt)?;
        self.forward_remote_edit();
        self.forward_remote_claims();
        crate::voxel_view::upload(&mut self.gpu, &mut self.game, &mut out);
        self.on_life(&out, dt);
        self.holding = out.holding.clone();
        self.notices.extend(out.notices.drain(..), now);
        self.show_save_notices(std::mem::take(&mut out.save_notices));
        let seconds = (now - self.start).as_secs_f64();
        self.overlay
            .update(&self.game, dt, seconds, self.vui.ui.paused());
        self.gpu.time_of_day = self.overlay.clock.fraction();
        self.update_goal();
        self.forward_remote_inventory(dt);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_time_is_split_without_loss_up_to_the_cap() {
        for ms in [0, 33, 100, 101, 999, 2000] {
            let (n, dt) = steps(Duration::from_millis(ms));
            assert!(dt <= STEP);
            let lost = Duration::from_millis(ms).saturating_sub(dt * n);
            assert!(lost < Duration::from_nanos(u64::from(n)));
        }
        let (n, dt) = steps(Duration::from_secs(3600));
        assert_eq!(dt * n, CATCH_UP);
    }
}
