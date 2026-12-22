//! 只有一份待展示的完整画面。它依赖已上传的网格、环境和实体，
//! 所以下一次上传必须在该画面消费或失效之后。没有跨帧的可写世界借用。

use super::Play;
use crate::probe;
use mw_graphics::Renderer;
use mw_play::FrameOutput;
use mw_player::{FrameInput, Hit};
use mw_scene::scene::{Cube, Frame};
use std::time::Instant;

pub(super) struct Snapshot {
    pub frame: Frame<'static>,
    pub marks: Vec<Cube>,
    pub full: egui::FullOutput,
}

impl Snapshot {
    fn display(self, gpu: &mut Renderer, ctx: &egui::Context) -> Result<(), String> {
        let frame = Frame {
            moving: &self.marks,
            ..self.frame
        };
        probe::timed("render", || gpu.draw(&frame, ctx, self.full, None))
    }
}

/// 只记录已展示的目标。待展示快照必须与它指向同一格、同一面，
/// 因此连续移动时即使下一次点击丢弃快照，也不会丢失目标切换。
#[derive(Default)]
pub(super) struct Display {
    target: Option<(glam::IVec3, glam::IVec3)>,
    last: Option<Instant>,
    interval: f32,
    work_ms: f32,
    pub frame_ms: f32,
}

fn target(hit: Option<Hit>) -> Option<(glam::IVec3, glam::IVec3)> {
    hit.map(|h| (h.cell, h.normal))
}

impl Display {
    pub(super) fn same_target(&self, hit: Option<Hit>) -> bool {
        self.last.is_some() && self.target == target(hit)
    }

    /// 仅填充快照时累计工作量，直到确实展示才采样。目标改变需补画时，
    /// 一轮也只按最终画面记一次。显示间隔独立于模拟时钟的步长上限。
    pub(super) fn record(
        &mut self,
        start: Instant,
        end: Instant,
        hit: Option<Hit>,
        priming: bool,
    ) -> bool {
        self.work_ms += (end - start).as_secs_f32() * 1000.;
        if priming {
            return false;
        }
        self.frame_ms += (std::mem::take(&mut self.work_ms) - self.frame_ms) * 0.05;
        self.target = target(hit);
        if let Some(last) = self.last.replace(end) {
            let dt = (end - last).as_secs_f32();
            if self.interval == 0. {
                self.interval = dt;
            } else {
                self.interval += (dt - self.interval) * 0.1;
            }
        }
        true
    }

    pub(super) fn fps(&self) -> f32 {
        if self.interval > 0. {
            self.interval.recip()
        } else {
            0.
        }
    }
}

fn immediate(input: &FrameInput) -> bool {
    input.mouse_delta != glam::Vec2::ZERO
        || input.attack_held
        || input.use_pressed
        || input.use_held
        || input.slot_key.is_some()
        || input.scroll != 0
}

impl Play {
    /// 窗口大小、输入目标或场景改变时，只保留必需的纹理增量。
    /// 世界操作与背包提交已在上一帧完成，不由画面控制其生命周期。
    pub(super) fn invalidate_snapshot(&mut self) {
        if let Some(previous) = self.ready.take() {
            self.gpu.apply_egui_textures(previous.full.textures_delta);
        }
    }

    pub(super) fn may_defer(&self) -> bool {
        self.net.is_none()
            && !self.command.active()
            && self.game.can_overlap()
            && !self.game.teleporting()
            && !self.vui.ui.open()
            && !self.vui.ui.paused()
            && !self.overlay.captures()
    }

    /// 返回世界结果、是否已经展示及本帧是否可延后展示。
    pub(super) fn update_frame(
        &mut self,
        input: &FrameInput,
        dt: f32,
    ) -> Result<(FrameOutput, bool, bool), String> {
        let dt = self.overlay.time_hold.dt(dt);
        let defer = self.may_defer()
            && !self.immediate
            && !self.shot
            && !self.overlay.gpu_export.wants_shot()
            && !self.pick
            && self.pad_ui.is_empty()
            && !immediate(input);
        self.immediate = false;
        if !defer {
            self.invalidate_snapshot();
        }
        let start = Instant::now();
        if let Some(previous) = self.ready.take() {
            let gpu = &mut self.gpu;
            let ctx = self.gui.egui_ctx();
            let (out, drawn, timing) = self
                .vui
                .overlap(&mut self.game, input, dt, || previous.display(gpu, ctx));
            let elapsed = start.elapsed();
            probe::frame_join(timing, elapsed);
            probe::step_times(self.game.step_times(), timing.simulation);
            drawn?;
            self.export_gpu();
            Ok((out, true, defer))
        } else {
            let out = probe::timed("update", || self.vui.frame(&mut self.game, input, dt));
            probe::step_times(self.game.step_times(), start.elapsed());
            Ok((out, false, defer))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_and_edits_present_immediately_even_while_walking() {
        let idle = FrameInput::default();
        assert!(!immediate(&idle));
        let mut moving = idle;
        moving.movement.forward = 1.;
        assert!(!immediate(&moving));
        for input in [
            FrameInput {
                mouse_delta: glam::Vec2::X,
                ..moving
            },
            FrameInput {
                mouse_delta: -glam::Vec2::Y,
                ..idle
            },
            FrameInput {
                attack_held: true,
                ..idle
            },
            FrameInput {
                use_held: true,
                ..idle
            },
            FrameInput {
                use_pressed: true,
                ..idle
            },
            FrameInput {
                slot_key: Some(0),
                ..idle
            },
            FrameInput { scroll: -1, ..idle },
            FrameInput {
                use_pressed: true,
                ..moving
            },
        ] {
            assert!(immediate(&input));
        }
    }

    #[test]
    fn only_distance_may_change_without_immediate_presentation() {
        use glam::IVec3;
        let now = Instant::now();
        let mut display = Display::default();
        let hit = Hit {
            cell: IVec3::X,
            normal: IVec3::Y,
            distance: 3.,
        };
        assert!(!display.same_target(None));
        display.record(now, now, Some(hit), false);
        assert!(display.same_target(Some(Hit {
            distance: 2.,
            ..hit
        })));
        assert!(!display.same_target(Some(Hit {
            cell: IVec3::Z,
            ..hit
        })));
        assert!(!display.same_target(Some(Hit {
            normal: -IVec3::Y,
            ..hit
        })));
        assert!(!display.same_target(None));
        display.record(now, now, None, false);
        assert!(display.same_target(None));
        assert!(!display.same_target(Some(hit)));
    }

    #[test]
    fn priming_counts_as_work_but_not_as_an_extra_display() {
        use std::time::Duration;
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let mut display = Display::default();
        assert!(display.record(now, now, None, false));
        assert!(!display.record(at(16), at(19), None, true));
        assert_eq!(display.fps(), 0.);
        assert!(display.record(at(19), at(20), None, false));
        assert!((display.fps() - 50.).abs() < 0.001);
        assert!((display.frame_ms - 4. * 0.05).abs() < 0.001);
    }
}
