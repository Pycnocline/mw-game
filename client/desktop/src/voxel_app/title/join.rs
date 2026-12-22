//! 联机页交来的登录请求：认证通过就进服，否则把原因显示在标题页。

use super::{super::shell::Launch, TitleScene};
use mw_ui::TitleAction;

impl TitleScene {
    pub(super) fn join(&mut self, action: TitleAction) -> Option<Launch> {
        let TitleAction::ConnectServer {
            addr,
            name,
            password,
            invite,
            register,
            mode,
        } = action
        else {
            return None;
        };
        match super::super::remote::enter(&addr, &name, &password, &invite, register, mode) {
            Ok(cfg) => Some(Launch::Remote(cfg)),
            Err(err) => {
                self.notice = Some(err);
                None
            }
        }
    }
}
