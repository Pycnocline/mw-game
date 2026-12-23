//! 筛选代码窗口：给管线入口或分拣管的一个出口写 `accept(item)`。
//!
//! 和控制器窗口一样用 egui 画。放行种数与错误来自 [`mw_play::select_rule`]，
//! 和设置时的判定是同一份；保存发一条 `rule:…:lua:…` 设置，单机直接设，联机发命令。

use super::machine::{MachineCmd, KIND_CONFIGURE};
use super::VoxelUi;
use crate::gameui::GameUi;
use mw_items::ItemRegistry;
use mw_play::{filter_item, list_item, rule_item, select_rule, VoxelGame, SCRIPT_PREFIX};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 新脚本的起始内容。
const TEMPLATE: &str = "function accept(item)\n    return item.name:find(\"锭\") ~= nil\nend\n";
/// 脚本字节上限，与沙盒一致。
const MAX_SOURCE: usize = 4096;

#[derive(Default)]
pub(super) struct Panel {
    /// 正在编辑的格子和出口（`None` 是入口）。
    target: Option<(BlockPos, Option<u8>)>,
    text: String,
    /// 上次检查过的文本和结果，没改动就不重跑。
    checked: Option<(String, Result<usize, String>)>,
    message: Option<String>,
    /// 这一帧要发出的设置文本。
    out: Option<String>,
}

impl Panel {
    fn check(&mut self, items: &ItemRegistry) -> &Result<usize, String> {
        if self.checked.as_ref().is_none_or(|c| c.0 != self.text) {
            let rule = format!("{SCRIPT_PREFIX}{}", self.text);
            let result = select_rule(items, &rule).map(|ids| ids.len());
            self.checked = Some((self.text.clone(), result));
        }
        &self.checked.as_ref().expect("刚写入").1
    }

    /// 能通过检查才保存，免得写进一条用不了的规则。
    fn save(&mut self, items: &ItemRegistry) -> bool {
        let Some((_, exit)) = self.target else {
            return false;
        };
        if self.text.len() > MAX_SOURCE || self.check(items).is_err() {
            return false;
        }
        self.out = Some(rule_item(exit, &format!("{SCRIPT_PREFIX}{}", self.text)));
        true
    }

    /// 清掉这个位置的规则。
    fn remove(&mut self) {
        if let Some((_, exit)) = self.target {
            self.out = Some(match exit {
                None => filter_item(&[]),
                Some(n) => list_item(n, &[]),
            });
        }
    }

    pub(super) fn draw(&mut self, ctx: &egui::Context, ui: &mut GameUi) {
        if self.target.is_none() || !matches!(ui.ui.screen, mw_ui::Screen::External) {
            return;
        }
        let mut open = true;
        let mut done = false;
        let mut sounds = Vec::new();
        egui::Window::new(tr("ui.script.title"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |win| {
                done = self.body(win, ui.items(), &mut sounds);
            });
        if !open {
            sounds.push(mw_ui::UiSound::Back);
        }
        if !open || done {
            ui.ui.close();
            ui.notify(UiAction::Closed);
        }
        ui.push_sounds(sounds);
    }

    /// 返回是否该关窗。
    fn body(
        &mut self,
        ui: &mut egui::Ui,
        items: &ItemRegistry,
        sounds: &mut Vec<mw_ui::UiSound>,
    ) -> bool {
        ui.set_width(520.0);
        egui::ScrollArea::vertical()
            .id_salt("filter_script")
            .max_height(260.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.text)
                        .code_editor()
                        .char_limit(MAX_SOURCE)
                        .desired_rows(14)
                        .desired_width(f32::INFINITY),
                );
            });
        ui.weak(tr("ui.script.help"));
        match self.check(items) {
            Ok(n) => ui.label(tr_args("ui.script.passes", &[("n", &n.to_string())])),
            Err(e) => ui.label(e.as_str()),
        };
        if let Some(message) = &self.message {
            ui.label(message);
        }
        let mut done = false;
        ui.horizontal(|ui| {
            let save = ui.button(tr("ui.script.save"));
            crate::sfx::push_egui_sound(sounds, &save, mw_ui::UiSound::Click);
            if save.clicked() {
                done = self.save(items);
            }
            let remove = ui.button(tr("ui.script.remove"));
            crate::sfx::push_egui_sound(sounds, &remove, mw_ui::UiSound::Click);
            if remove.clicked() {
                self.remove();
                done = true;
            }
        });
        done
    }
}

impl VoxelUi {
    /// 打开代码窗口；`rule` 是这个位置现有的规则原文。
    pub(super) fn show_script(&mut self, pos: BlockPos, exit: Option<u8>, rule: Option<&str>) {
        let source = rule.and_then(|r| r.strip_prefix(SCRIPT_PREFIX));
        self.script = Panel {
            target: Some((pos, exit)),
            text: source.unwrap_or(TEMPLATE).to_owned(),
            ..Panel::default()
        };
        self.ui.ui.open_external();
        self.ui.notify(UiAction::Opened);
    }

    /// 发出窗口这一帧排下的设置。
    pub(super) fn apply_script(&mut self, game: &mut VoxelGame) {
        let (Some((pos, _)), Some(spec)) = (self.script.target, self.script.out.take()) else {
            return;
        };
        if self.local.online {
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: spec,
                count: 1,
            });
        } else if let Err(e) = game.configure_pipe(pos, &spec) {
            // 保存前已经通过同一份判定，走到这里只会是管子刚被拆掉。
            eprintln!("{}", tr_args("desk.vui.sorter_failed", &[("err", &e)]));
        }
    }
}

#[cfg(test)]
mod tests;
