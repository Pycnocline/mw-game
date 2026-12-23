//! 帧率与 F3 调试面板的文字行。

use super::Play;

impl Play {
    /// 屏幕中下方的提示。没有别的提示时，停住的时间一直显示，免得看着像死机。
    pub(super) fn notice_line(&mut self, now: std::time::Instant) -> Option<String> {
        if let Some(text) = self.notices.current(now) {
            return Some(text.to_owned());
        }
        // 超分对比开着时常驻一行算法和耗时。
        #[cfg(feature = "lab")]
        if let Some(line) = crate::lab::upscale::line(&self.gpu) {
            return Some(line);
        }
        let ms = self.game.global_time_ms().to_string();
        let held = self.overlay.time_hold.held();
        held.then(|| mw_ui::i18n::tr_args("desk.time_hold.line", &[("ms", &ms)]))
    }

    /// 把帧率和 F3 面板的世界信息行交给 HUD。
    pub(super) fn finish_hud(
        &self,
        hud: &mut crate::overlay::HudInfo<'_>,
        out: &mw_play::FrameOutput,
    ) {
        use mw_ui::i18n::{tr, tr_args};
        self.show_fps(hud);
        hud.dash = self.dash_lines();
        // 用触屏时按钮就在屏幕上，不提示键盘按键。
        hud.prompt_hint = (!self.touch.seen()).then(|| {
            mw_ui::hud_hint(
                self.pad.prompt_mode(),
                &self.vui.ui.ui.settings.keys,
                &self.vui.ui.ui.settings.pad_binds,
            )
        });
        if !self.overlay.debug {
            return;
        }
        hud.extra
            .push(super::status::threads_line(&self.game, self.thread_auto));
        if let Some(vs) = self.gpu.voxel_stats() {
            hud.extra.push(super::status::render_stats_line(vs));
        }
        hud.extra.push(self.resolution_line());
        hud.extra.push(self.generation_line());
        let view = match self.overlay.view {
            mw_player::ViewMode::First => "desk.flow.view_first",
            mw_player::ViewMode::Back => "desk.flow.view_back",
            mw_player::ViewMode::Front => "desk.flow.view_front",
        };
        let view = tr(view);
        hud.extra
            .push(tr_args("desk.flow.view_line", &[("view", &view)]));
        let head = self.game.player().camera().eye.floor().as_ivec3();
        if let Some(l) = self.game.light_at(head) {
            let (sky, block) = (l.sky.to_string(), l.block.to_string());
            hud.extra.push(tr_args(
                "desk.flow.light_line",
                &[("sky", &sky), ("block", &block)],
            ));
        }
        if let Some(biome) = self.game.biome_name_at(head) {
            hud.extra
                .push(tr_args("desk.flow.biome_line", &[("biome", biome)]));
        }
        let phase_key = if self.overlay.clock.is_day() {
            "desk.hud.day"
        } else {
            "desk.hud.night"
        };
        let (weather, phase) = (self.game.weather_id(), tr(phase_key));
        hud.extra.push(tr_args(
            "desk.flow.env_line",
            &[("weather", &weather), ("phase", &phase)],
        ));
        if let Some(hit) = out.target {
            let name = self.game.block_name_at(hit.cell).unwrap_or_default();
            let c = hit.cell;
            let (x, y, z) = (c.x.to_string(), c.y.to_string(), c.z.to_string());
            let args = [("name", name.as_str()), ("x", &x), ("y", &y), ("z", &z)];
            hud.extra.push(tr_args("desk.flow.target_line", &args));
        }
        let (chunks, hitbox) = (on(self.overlay.show_chunks), on(self.overlay.show_hitbox));
        hud.extra.push(tr_args(
            "desk.flow.debug_keys",
            &[("chunks", &chunks), ("hitbox", &hitbox)],
        ));
    }
}

fn on(v: bool) -> String {
    mw_ui::i18n::tr(if v { "desk.flow.on" } else { "desk.flow.off" })
}
