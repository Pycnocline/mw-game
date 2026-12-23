//! 每帧检查超分是否生效，提示回退并给 F3 显示实际使用的算法。

use super::{method, Play, UpscaleMethod};

impl Play {
    /// 每帧看一眼超分有没有启用失败。只在玩家自己打开时提示，且只提示一次；
    /// 设置保留，换台电脑或驱动后仍可用。
    pub(in crate::voxel_app) fn watch_quality(&mut self) {
        let settings = &self.vui.ui.ui.settings;
        let ai = settings.upscale.ai_active();
        let asked = ai || settings.upscale.temporal == Some(true);
        let automatic = !ai && settings.upscale.scale.is_none();
        if automatic && !self.shaders.unavailable && self.gpu.render_size().1.is_some() {
            self.shaders.unavailable = true;
            self.apply_quality();
            return;
        }
        // 玩家自己选了比例时的耗时说明不了原生分辨率有多慢。
        let slow = |ms| automatic && self.shaders.auto.observe(ms);
        if self.gpu.gpu_ms().is_some_and(slow) {
            self.apply_quality();
            return;
        }
        let requested = method(settings);
        let used = self.gpu.upscale_method();
        let refused = settings.upscale.temporal() && self.gpu.upscale_refused().is_some();
        let notice = match (requested, used) {
            (UpscaleMethod::Ai, Some(UpscaleMethod::Own)) if refused => {
                Some("desk.upscale.ai_unavailable")
            }
            (UpscaleMethod::XessSr, _) if refused => Some("desk.upscale.xess_unavailable"),
            _ => None,
        };
        if let Some(key) = notice {
            if self.shaders.refusal_shown != Some(requested) {
                self.shaders.refusal_shown = Some(requested);
                self.set_notice(mw_ui::i18n::tr(key));
            }
        } else {
            self.shaders.refusal_shown = None;
        }
        if !asked || self.shaders.warned || self.gpu.render_size().1.is_none() {
            return;
        }
        self.shaders.warned = true;
        self.set_notice(mw_ui::i18n::tr("desk.upscale.unavailable"));
    }

    /// F3 里的一行：场景实际绘制的尺寸，以及超分是否真的在用。
    pub(in crate::voxel_app) fn resolution_line(&self) -> String {
        let ([w, h], problem) = self.gpu.render_size();
        let u = &self.vui.ui.ui.settings.upscale;
        let state = match self.gpu.upscale_method() {
            Some(UpscaleMethod::Ai) => "ai",
            Some(UpscaleMethod::XessSr) => "xess",
            Some(UpscaleMethod::Own) if u.ai_active() && self.gpu.upscale_refused().is_some() => {
                "ai_fallback"
            }
            Some(UpscaleMethod::Own) => "own",
            Some(UpscaleMethod::General) => "on",
            None if problem.is_some() => "failed",
            None if u.temporal() => "waiting",
            None => "off",
        };
        mw_ui::i18n::tr_args(
            "desk.hud.dbg_scene",
            &[
                ("w", &w.to_string()),
                ("h", &h.to_string()),
                ("up", &mw_ui::i18n::tr(&format!("desk.hud.upscale.{state}"))),
            ],
        )
    }
}
