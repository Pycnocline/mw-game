//! 手机上切到后台再回来：系统会收回窗口，也随时可能直接结束程序。
//!
//! 离开时先存档再放掉窗口画面，世界停住不走；回来时在同一个显卡设备上重建画面，
//! 贴图和区块网格都还在，不用重新加载。桌面系统不会发这两个通知。

use super::shell::{App, Scene, Shell};
use std::time::Instant;

impl App {
    /// 窗口要没了。
    pub(super) fn sleep(&mut self) {
        self.asleep = true;
        match &mut self.scene {
            Some(Scene::Play(play)) => {
                play.on_focus(false);
                play.save();
                play.halt_host();
                play.invalidate_snapshot();
                play.gpu.suspend_window();
            }
            Some(Scene::Title(title)) => title.shell_mut().gpu.suspend_window(),
            Some(Scene::Loading(loading)) => loading.shell_mut().gpu.suspend_window(),
            Some(Scene::Perf(perf)) => perf.shell_mut().gpu.suspend_window(),
            None => {}
        }
    }

    /// 窗口回来了。没有睡过时什么都不做。
    pub(super) fn wake(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.asleep) {
            return Ok(());
        }
        let (window, gpu) = match &mut self.scene {
            Some(Scene::Play(play)) => {
                // 离开的这段时间不补算。
                play.last = Instant::now();
                (&play.window, &mut play.gpu)
            }
            Some(Scene::Title(title)) => {
                let Shell { window, gpu, .. } = title.shell_mut();
                (&*window, gpu)
            }
            Some(Scene::Loading(loading)) => {
                let Shell { window, gpu, .. } = loading.shell_mut();
                (&*window, gpu)
            }
            Some(Scene::Perf(perf)) => {
                let Shell { window, gpu, .. } = perf.shell_mut();
                (&*window, gpu)
            }
            None => return Ok(()),
        };
        gpu.resume_window(window.clone(), window.inner_size().into())?;
        window.request_redraw();
        Ok(())
    }
}
