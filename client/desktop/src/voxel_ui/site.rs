//! 站点页：右键基因实验室终端这类站点方块，看状态、按按钮。
//!
//! 单机内容来自 `VoxelGame::site_page_at`，联机来自服务端的窗口查询；这里只做本地化与摆页。
//! 联机按按钮发 `Configure` 命令，设置文本是 `site:<按钮键>`。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_play::{SitePage, SiteValue, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 开着的站点页。
#[derive(Clone)]
pub(super) struct OpenSite {
    pos: BlockPos,
    actions: Vec<mw_play::SiteAction>,
    /// 内容来自服务端时，按钮也要发给服务端。
    remote: bool,
}

impl VoxelUi {
    /// 单机右键站点方块：读页面并打开。那里没有站点时什么也不开。
    pub(super) fn open_site(&mut self, game: &VoxelGame, pos: BlockPos) {
        if let Some(page) = game.site_page_at(pos) {
            self.show_site(pos, &page, false);
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 联机：服务端回来的站点页。窗口之外的刷新不开页。
    pub(super) fn adopt_site(&mut self, pos: BlockPos, page: &SitePage, open: bool) {
        if open || self.open_site_pos() == Some(pos) {
            self.show_site(pos, page, true);
        }
        if open {
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 正开着的联机站点页位置，供定时刷新。
    pub(super) fn open_site_pos(&self) -> Option<BlockPos> {
        let site = self.site_at.as_ref().filter(|s| s.remote)?;
        self.ui.ui.site_open().then_some(site.pos)
    }

    fn show_site(&mut self, pos: BlockPos, page: &SitePage, remote: bool) {
        let rows = page
            .rows
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    SiteValue::Text(t) => t.clone(),
                    SiteValue::Key(k) => tr(&format!("ui.site.value.{k}")),
                };
                tr_args(&format!("ui.site.row.{key}"), &[("v", &value)])
            })
            .collect();
        let buttons = page
            .actions
            .iter()
            .map(|a| tr(&format!("ui.site.act.{}", a.key)))
            .collect();
        self.site_at = Some(OpenSite {
            pos,
            actions: page.actions.clone(),
            remote,
        });
        let title = tr(&format!("ui.site.title.{}", page.kind));
        self.ui.ui.open_site(title, rows, buttons);
    }

    /// 站点页按钮：发命令并刷新页面，失败时返回给玩家看的提示。
    pub fn press_site(&mut self, game: &mut VoxelGame, index: usize) -> Option<String> {
        let OpenSite {
            pos,
            actions,
            remote,
        } = self.site_at.clone()?;
        let action = actions.get(index)?;
        if remote {
            // 页面等服务端落定后重新查询再刷新。
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: format!("site:{}", action.key),
                count: 1,
            });
            return None;
        }
        let failed = game
            .site_press(pos, action)
            .err()
            .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
        if let Some(page) = game.site_page_at(pos) {
            self.show_site(pos, &page, false);
        }
        failed
    }
}
