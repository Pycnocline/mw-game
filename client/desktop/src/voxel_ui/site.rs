//! 站点页：右键基因实验室终端这类站点方块，看状态、按按钮。
//!
//! 单机内容来自 `VoxelGame::site_page_at`，联机来自服务端的窗口查询；这里只做本地化与摆页。
//! 联机按按钮发 `Configure` 命令，设置文本是 `site:<按钮键>`。

use super::machine::{KIND_CONFIGURE, KIND_INSERT, KIND_TAKE};
use super::site_gaps::{self, gaps};
use super::site_tone::tone;
use super::{site_research, site_rig, site_station, MachineCmd, VoxelUi};
use mw_play::{SitePage, SiteValue, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 搬东西的按钮：文案键、物品名、件数。
fn transfer(key: &str) -> Option<(&'static str, &str, u32)> {
    mw_play::parse_take(key)
        .map(|(item, n)| ("ui.site.act.take", item, n))
        .or_else(|| mw_play::parse_put(key).map(|(item, n)| ("ui.site.act.put", item, n)))
}

/// 盘面格子按钮的字样；不是格子按钮返回 `None`。
fn cell_face(key: &str) -> Option<String> {
    let (_, face) = key.strip_prefix("cell:")?.split_once(':')?;
    Some(face.to_owned())
}

/// 开着的站点页。
#[derive(Clone)]
pub(super) struct OpenSite {
    pos: BlockPos,
    actions: Vec<mw_play::SiteAction>,
    /// 内容来自服务端时，按钮也要发给服务端。
    remote: bool,
    /// 页面列出的厂房缺口，关窗后仍在世界里高亮，补好或换看别的站点时更新。
    pub(super) gaps: Vec<BlockPos>,
    /// 玩家收起了缺口描边。
    pub(super) hidden: bool,
    /// 单机重读页面的倒计时（秒）。
    refresh: f32,
}

/// 单机页面每隔这么多秒重读一次，与联机的查询间隔一致。
const REFRESH: f32 = 1.;

/// 搭建清单上一键搭建按钮的键。
pub(super) const ONE_CLICK: &str = "megabuild";
/// 连厂房一起搭的按钮的键。
pub(super) const WITH_HALL: &str = "megabuild_hall";

impl OpenSite {
    /// 只带按钮的清单页，`keys` 是各按钮的键。
    pub(super) fn buttons(pos: BlockPos, keys: impl IntoIterator<Item = String>) -> Self {
        let action = |key: String| mw_play::SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        };
        Self {
            pos,
            actions: keys.into_iter().map(action).collect(),
            remote: false,
            gaps: Vec::new(),
            hidden: false,
            // 清单不是站点页面，不重读，免得被同一格的站点页面顶掉。
            refresh: f32::INFINITY,
        }
    }
}

impl VoxelUi {
    /// 单机右键站点方块：读页面并打开。那里没有站点时什么也不开。
    pub(super) fn open_site(&mut self, game: &VoxelGame, pos: BlockPos) {
        if let Some(page) = game.site_page_at(pos) {
            self.show_site(game, pos, &page, false);
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 联机：服务端回来的站点页。窗口之外的刷新不开页。
    pub(super) fn adopt_site(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        page: &SitePage,
        open: bool,
    ) {
        if open || (self.ui.ui.site_open() && self.open_site_pos() == Some(pos)) {
            self.show_site(game, pos, page, true);
        } else if let Some(site) = self.site_at.as_mut().filter(|s| s.pos == pos) {
            // 窗口已关，只更新还在高亮的缺口。
            site.gaps = gaps(page);
        }
        if open {
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 正开着、或缺口还在高亮的联机站点页位置，供定时刷新。
    pub(super) fn open_site_pos(&self) -> Option<BlockPos> {
        let site = self.site_at.as_ref().filter(|s| s.remote)?;
        (self.ui.ui.site_open() || !site.gaps.is_empty()).then_some(site.pos)
    }

    /// 单机：开着页面，或还有缺口在高亮时，定时重读。终端拆掉后不再高亮。
    pub(super) fn tick_site(&mut self, game: &VoxelGame, dt: f32) {
        let open = self.ui.ui.site_open();
        let Some(site) = self.site_at.as_mut().filter(|s| !s.remote) else {
            return;
        };
        if !open && site.gaps.is_empty() {
            return;
        }
        site.refresh -= dt;
        if site.refresh > 0. {
            return;
        }
        site.refresh = REFRESH;
        let pos = site.pos;
        match game.site_page_at(pos) {
            Some(page) if open => self.show_site(game, pos, &page, false),
            page => site.gaps = page.as_ref().map(gaps).unwrap_or_default(),
        }
    }

    pub(crate) fn show_site(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        page: &SitePage,
        remote: bool,
    ) {
        let rows = page
            .rows
            .iter()
            .map(|(key, value)| {
                let named = mw_play::goods_name(self.ui.items(), value).map(SiteValue::Text);
                let value = named.as_ref().unwrap_or(value);
                site_station::row(key, value).unwrap_or_else(|| site_research::row(key, value))
            })
            .collect();
        // 同一座厂房刷新页面时，描边收着的还收着。
        let before = self.site_at.as_ref().filter(|s| s.pos == pos);
        let hidden = before.is_some_and(|s| s.hidden);
        let gaps = gaps(page);
        let local = site_gaps::buttons(&gaps, hidden);
        let actions = [page.actions.clone(), local].concat();
        let items = self.ui.items();
        let buttons = actions
            .iter()
            .map(|a| match transfer(&a.key) {
                _ if cell_face(&a.key).is_some() => cell_face(&a.key).unwrap_or_default(),
                Some((label, item, n)) => {
                    let name = items
                        .id(item)
                        .map(|i| mw_ui::i18n::item_def_name(items.get(i)));
                    let name = name.unwrap_or_else(|| item.to_owned());
                    tr_args(label, &[("item", &name), ("n", &n.to_string())])
                }
                None => {
                    let own = site_station::label(&a.key)
                        .or_else(|| site_rig::label(&a.key))
                        .or_else(|| site_gaps::label(&a.key));
                    own.unwrap_or_else(|| site_research::button(&a.key))
                }
            })
            .collect();
        self.site_at = Some(OpenSite {
            pos,
            actions,
            remote,
            gaps,
            hidden,
            refresh: REFRESH,
        });
        // 厂房设备的每一块用自己的名字，别的站点用这类页面的名字。
        let title = match &*page.kind {
            "piece" | "part" => super::title::title(game, pos),
            kind => tr(&format!("ui.site.title.{kind}")),
        };
        self.ui.ui.open_site(title, rows, buttons);
        let cells = page.actions.iter().filter(|a| cell_face(&a.key).is_some());
        self.ui.ui.set_site_grid(cells.count());
        let tones = page.rows.iter().map(|(_, value)| tone(value)).collect();
        self.ui.ui.mark_site_rows(tones);
    }

    /// 开着的页面上键为 `key` 的按钮是第几个。
    pub(crate) fn site_button(&self, key: &str) -> Option<usize> {
        let mut actions = self.site_at.as_ref()?.actions.iter();
        actions.position(|a| &*a.key == key)
    }

    /// 站点页按钮：发命令并刷新页面，失败时返回给玩家看的提示。
    pub fn press_site(&mut self, game: &mut VoxelGame, index: usize) -> Option<String> {
        let OpenSite {
            pos,
            actions,
            remote,
            ..
        } = self.site_at.clone()?;
        let action = actions.get(index)?;
        if action.key == ONE_CLICK || action.key == WITH_HALL {
            let hall = action.key == WITH_HALL;
            return self.press_build(game, pos, hall);
        }
        if let Some(id) = mw_play::parse_print(&action.key) {
            self.open_print(game, pos, id);
            return None;
        }
        if let Some(said) = self.press_gaps(game, &action.key) {
            return said;
        }
        if let Some(said) = self.press_raise(game, pos, &action.key) {
            return said;
        }
        let handled = self.press_rig(game, pos, &action.key, remote);
        let handled = handled.or_else(|| self.press_station(game, &action.key, &actions, remote));
        if let Some(failed) = handled {
            // 联机页面每秒重新查询；单机这里直接重读。
            if let Some(page) = (!remote).then(|| game.site_page_at(pos)).flatten() {
                self.show_site(game, pos, &page, false);
            }
            return failed;
        }
        if action.key.starts_with("specimen_") {
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: KIND_CONFIGURE,
                    item: format!("specimen:{}", action.key),
                    count: 1,
                });
                return None;
            }
            let failed = self
                .ui
                .with_survival(|s| game.move_specimen(s, pos, &action.key))
                .err()
                .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
            if let Some(page) = game.site_page_at(pos) {
                self.show_site(game, pos, &page, false);
            }
            return failed;
        }
        if action.key == "register" || action.key.starts_with("unlock:") {
            let failed = self.press_research(game, &action.key);
            // 联机页面每秒重新查询；单机这里直接重读。
            if !remote {
                if let Some(page) = game.site_page_at(pos) {
                    self.show_site(game, pos, &page, false);
                }
            }
            return failed;
        }
        if let Some((_, item, n)) = transfer(&action.key) {
            let put = mw_play::parse_put(&action.key).is_some();
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: if put { KIND_INSERT } else { KIND_TAKE },
                    item: item.to_owned(),
                    count: n,
                });
                return None;
            }
            let failed = self
                .ui
                .with_survival(|s| match put {
                    true => game.put_input(s, pos, item, n),
                    false => game.take_output(s, pos, item, n),
                })
                .err()
                .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
            if let Some(page) = game.site_page_at(pos) {
                self.show_site(game, pos, &page, false);
            }
            return failed;
        }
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
            self.show_site(game, pos, &page, false);
        }
        failed
    }
}
