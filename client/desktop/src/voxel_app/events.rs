//! 窗口事件分派：缩放、焦点、键鼠和输入法事件交给对应模块。

use super::{command, Play};
use winit::{
    event::{ElementState, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
};

impl Play {
    pub(super) fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<(), String> {
        let _ = self.gui.on_window_event(&self.window, &event);
        // 持续移动且目标不变时可延迟展示。转头和交互边沿需要当帧呈现。
        if matches!(&event, WindowEvent::KeyboardInput { event, .. } if !event.repeat)
            || matches!(
                event,
                WindowEvent::MouseInput { .. }
                    | WindowEvent::Touch(_)
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::Ime(_)
                    | WindowEvent::Focused(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::Resized(_)
            )
        {
            self.immediate = true;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.save_on_exit();
                events.exit()
            }
            WindowEvent::Focused(focused) => self.on_focus(focused),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.gpu.resize(size.into());
                self.recheck_room();
                self.apply_quality();
            }
            WindowEvent::RedrawRequested => self.draw(events)?,
            // 安卓的返回键没有物理键码：关掉当前窗口，或打开暂停菜单。
            WindowEvent::KeyboardInput { event, .. }
                if event.logical_key == Key::Named(NamedKey::BrowserBack) =>
            {
                if event.state == ElementState::Pressed && !event.repeat {
                    self.touch_key(mw_ui::Key::Escape);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.keyboard(event),
            WindowEvent::Touch(touch) => self.touch_event(touch),
            WindowEvent::Ime(ime) => self.ime_event(ime),
            WindowEvent::CursorMoved { position, .. } => self.cursor_moved(position),
            WindowEvent::MouseInput { button, state, .. } => {
                self.mouse_button(button, state == ElementState::Pressed)
            }
            WindowEvent::MouseWheel { delta, .. } if self.overlay.map.open => {
                let y = command::wheel_up(delta);
                self.overlay.map.zoom(y.signum() as i32);
            }
            WindowEvent::MouseWheel { delta, .. } if self.command.active() => {
                self.command_wheel(delta)
            }
            WindowEvent::MouseWheel { delta, .. } if self.locked => {
                let y = command::wheel_up(delta);
                self.scroll -= y.signum() as i32;
            }
            _ => {}
        }
        Ok(())
    }
}
