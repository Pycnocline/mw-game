//! 窗口画面：取下一张、改配置，以及借给呈现线程。
use super::Screen;
use crate::device_select::pick_mode;
use wgpu::*;

/// 把新的窗口配置转给借走画面的线程。
pub type Configure = Box<dyn Fn(SurfaceConfiguration)>;

impl Screen {
    /// Whether the window frame can be copied out for a screenshot.
    pub fn can_copy_surface(&self) -> bool {
        self.surface
            .as_ref()
            .is_some_and(|(_, c)| c.usage.contains(TextureUsages::COPY_SRC))
    }

    /// Switches between synchronised presentation and the fastest unsynchronised
    /// mode the surface offers. Returns the mode now in use.
    pub fn set_vsync(&mut self, on: bool) -> PresentMode {
        let mode = pick_mode(on, &self.modes);
        if let Some((_, config)) = &mut self.surface {
            if config.present_mode != mode {
                config.present_mode = mode;
                self.configure();
            }
        }
        mode
    }

    /// 让改过的窗口配置生效；画面借出时由借走它的线程来做。
    fn configure(&self) {
        match (&self.surface, &self.borrower) {
            (Some((Some(surface), config)), _) => surface.configure(&self.device, config),
            (Some((None, config)), Some(tell)) => tell(config.clone()),
            _ => {}
        }
    }

    /// 借出窗口画面。借出期间 [`Self::acquire`] 拿不到画面。离屏或已借出时为 `None`。
    pub fn lend_surface(&mut self) -> Option<(Surface<'static>, SurfaceConfiguration)> {
        let (surface, config) = self.surface.as_mut()?;
        Some((surface.take()?, config.clone()))
    }

    /// 借出期间的配置改动发给 `tell`。
    pub fn set_borrower(&mut self, tell: Configure) {
        self.borrower = Some(tell);
    }

    pub fn return_surface(&mut self, surface: Surface<'static>) {
        self.borrower = None;
        if let Some((slot, _)) = &mut self.surface {
            *slot = Some(surface);
        }
        self.configure();
    }

    pub fn present_mode(&self) -> Option<PresentMode> {
        self.surface.as_ref().map(|(_, c)| c.present_mode)
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        let size = size.map(|v| v.clamp(1, self.device.limits().max_texture_dimension_2d));
        if size == self.size {
            return;
        }
        self.size = size;
        if let Some((_, config)) = &mut self.surface {
            config.width = size[0];
            config.height = size[1];
            self.configure();
        }
    }

    pub fn acquire(&self) -> Result<Option<SurfaceTexture>, String> {
        let Some((Some(surface), config)) = &self.surface else {
            return Ok(None);
        };
        use CurrentSurfaceTexture as Frame;
        match surface.get_current_texture() {
            Frame::Success(t) | Frame::Suboptimal(t) => Ok(Some(t)),
            Frame::Lost | Frame::Outdated => {
                surface.configure(&self.device, config);
                Ok(None)
            }
            Frame::Timeout | Frame::Occluded => Ok(None),
            Frame::Validation => Err("获取窗口帧时图形校验失败".into()),
        }
    }
}
