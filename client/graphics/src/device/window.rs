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

    /// 系统要收回窗口：丢掉画面，设备和已上传的资源都留着。之后照常可以画，只是不出画面。
    pub fn drop_surface(&mut self) {
        if let Some((slot, _)) = &mut self.surface {
            self.device.poll(PollType::wait_indefinitely()).ok();
            *slot = None;
        }
    }

    /// 窗口回来了：在同一个设备上给它建新画面，沿用原来的格式和呈现方式。
    pub fn renew_surface(
        &mut self,
        target: SurfaceTarget<'static>,
        size: [u32; 2],
    ) -> Result<(), String> {
        let Some((slot, _)) = &mut self.surface else {
            return Ok(());
        };
        *slot = None;
        *slot = Some(
            self.instance
                .create_surface(target)
                .map_err(|e| e.to_string())?,
        );
        self.size = [0; 2];
        self.resize(size);
        Ok(())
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
        // 桌面显卡用不着等，免得影响高刷新率。
        if cfg!(target_os = "android") && !self.backlog.settled(&self.device) {
            return Ok(None);
        }
        use CurrentSurfaceTexture as Frame;
        match surface.get_current_texture() {
            Frame::Success(t) | Frame::Suboptimal(t) => Ok(Some(t)),
            Frame::Lost | Frame::Outdated => {
                surface.configure(&self.device, config);
                Ok(None)
            }
            Frame::Timeout | Frame::Occluded => Ok(None),
            Frame::Validation => Err(match self.backlog.lost() {
                Some(why) => format!("显卡已丢失：{why}"),
                None => "获取窗口帧时图形校验失败".into(),
            }),
        }
    }
}

impl crate::Renderer {
    /// 系统收回了窗口（手机切到后台）。资源都留着，画了也不出画面。
    pub fn suspend_window(&mut self) {
        self.screen.drop_surface();
    }

    /// 窗口回来后接着画，不用重新上传任何东西。
    pub fn resume_window(
        &mut self,
        target: impl Into<SurfaceTarget<'static>>,
        size: [u32; 2],
    ) -> Result<(), String> {
        self.screen.renew_surface(target.into(), size)
    }
}
