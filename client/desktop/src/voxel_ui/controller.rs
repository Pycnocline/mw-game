//! 工厂控制器的程序窗口：给连上的方块起名，用句式或 Luau 写程序。
//!
//! 多行编辑要光标、选区和输入法，所以这一页直接用 egui 画；界面库只占一个
//! [`mw_ui::Screen::External`] 接管输入。保存时统一转成固定写法的 Luau 交给工厂，
//! 单机直接设置，联机发设置命令。

use super::VoxelUi;
use crate::gameui::GameUi;
use mw_items::ItemRegistry;
use mw_play::VoxelGame;
use mw_program::{from_luau, parse_sentence, print_sentence, to_luau, Names, Program};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

const PROGRAM: &str = "ctl:program:";
const NAME: &str = "ctl:name:";
const AT: &str = "ctl:at:";

/// 物品名字与键的对照：名字要能唯一指回一个物品才用名字。
struct ItemNames<'a> {
    items: &'a ItemRegistry,
    by_name: BTreeMap<&'a str, Option<&'a str>>,
}

impl<'a> ItemNames<'a> {
    fn new(items: &'a ItemRegistry) -> Self {
        let mut by_name = BTreeMap::new();
        for id in items.ids() {
            let item = items.get(id);
            by_name
                .entry(item.name.as_str())
                .and_modify(|key| *key = None)
                .or_insert(Some(item.key.as_str()));
        }
        Self { items, by_name }
    }
}

impl Names for ItemNames<'_> {
    fn name(&self, key: &str) -> Option<&str> {
        let name = self.items.get(self.items.id(key)?).name.as_str();
        (self.by_name.get(name) == Some(&Some(key))).then_some(name)
    }

    fn key(&self, word: &str) -> Option<&str> {
        match self.items.id(word) {
            Some(id) => Some(&self.items.get(id).key),
            None => self.by_name.get(word).copied().flatten(),
        }
    }
}

/// 一个连上的方块：位置、方块名、现用名字和正在编辑的名字。
struct Device {
    at: BlockPos,
    block: String,
    saved: String,
    label: String,
}

#[derive(Default)]
pub(super) struct Panel {
    pos: Option<BlockPos>,
    /// 正在用 Luau 编辑；否则是句式。
    luau: bool,
    text: String,
    devices: Vec<Device>,
    message: Option<String>,
    /// 这一帧要发出的设置文本。
    out: Vec<String>,
}

impl Panel {
    fn load(&mut self, game: &VoxelGame, names: &dyn Names, config: &[String]) {
        self.devices.clear();
        self.text.clear();
        self.message = None;
        for line in config {
            if let Some(source) = line.strip_prefix(PROGRAM) {
                match from_luau(source) {
                    Ok(p) => self.text = self.print(&p.program, names),
                    Err(e) => self.message = Some(e.to_string()),
                }
            } else if let Some((at, label)) = line.strip_prefix(AT).and_then(|r| r.split_once(':'))
            {
                let mut v = at.split(',').filter_map(|n| n.parse().ok());
                let (Some(x), Some(y), Some(z)) = (v.next(), v.next(), v.next()) else {
                    continue;
                };
                let at = BlockPos::new(x, y, z);
                self.devices.push(Device {
                    at,
                    block: block_name(game, names, at),
                    saved: label.to_owned(),
                    label: label.to_owned(),
                });
            }
        }
    }

    fn print(&self, program: &Program, names: &dyn Names) -> String {
        if self.luau {
            to_luau(program)
        } else {
            print_sentence(program, names)
        }
    }

    fn parse(&self, names: &dyn Names) -> Result<Program, mw_program::Error> {
        let parsed = if self.luau {
            from_luau(&self.text)
        } else {
            parse_sentence(&self.text, names)
        };
        parsed.map(|p| p.program)
    }

    /// 换一种写法；现有文本读不懂时留在原处并说明原因。
    fn switch(&mut self, luau: bool, names: &dyn Names) {
        if luau == self.luau {
            return;
        }
        match self.parse(names) {
            Ok(program) => {
                self.luau = luau;
                self.text = self.print(&program, names);
                self.message = None;
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    /// 改过的名字和整份程序排进发送队列。
    fn save(&mut self, names: &dyn Names) {
        for d in &mut self.devices {
            let label = d.label.trim().to_owned();
            if label != d.saved {
                self.out
                    .push(format!("{NAME}{},{},{}:{label}", d.at.x, d.at.y, d.at.z));
                d.saved = label;
            }
        }
        match self.parse(names) {
            Ok(program) => {
                self.out.push(format!("{PROGRAM}{}", to_luau(&program)));
                // 名字对不上时程序什么都不做，保存时就说出来。
                let missing: Vec<_> = program
                    .labels()
                    .into_iter()
                    .filter(|l| !self.devices.iter().any(|d| d.saved == *l))
                    .collect();
                self.message = Some(if missing.is_empty() {
                    tr("ui.controller.saved")
                } else {
                    tr_args("ui.controller.missing", &[("names", &missing.join("、"))])
                });
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    pub(super) fn draw(&mut self, ctx: &egui::Context, ui: &mut GameUi) {
        if self.pos.is_none() || !matches!(ui.ui.screen, mw_ui::Screen::External) {
            return;
        }
        let mut open = true;
        let mut sounds = Vec::new();
        egui::Window::new(tr("ui.controller.title"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |win| {
                self.body(win, &ItemNames::new(ui.items()), &mut sounds);
            });
        if !open {
            sounds.push(mw_ui::UiSound::Back);
            ui.ui.close();
            ui.notify(UiAction::Closed);
        }
        ui.push_sounds(sounds);
    }

    fn body(&mut self, ui: &mut egui::Ui, names: &dyn Names, sounds: &mut Vec<mw_ui::UiSound>) {
        ui.set_width(520.0);
        ui.label(tr("ui.controller.devices"));
        if self.devices.is_empty() {
            ui.weak(tr("ui.controller.none"));
        }
        egui::ScrollArea::vertical()
            .id_salt("controller_devices")
            .max_height(110.0)
            .show(ui, |ui| {
                for d in &mut self.devices {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut d.label)
                                .char_limit(mw_program::MAX_LABEL)
                                .hint_text(tr("ui.controller.name_hint"))
                                .desired_width(160.0),
                        );
                        let at = format!("{}, {}, {}", d.at.x, d.at.y, d.at.z);
                        ui.label(tr_args(
                            "ui.controller.device",
                            &[("block", &d.block), ("at", &at)],
                        ));
                    });
                }
            });
        ui.separator();
        let mut luau = self.luau;
        ui.horizontal(|ui| {
            let a = ui.selectable_value(&mut luau, false, tr("ui.controller.sentence"));
            let b = ui.selectable_value(&mut luau, true, "Luau");
            crate::sfx::push_egui_sound(sounds, &a, mw_ui::UiSound::Tab);
            crate::sfx::push_egui_sound(sounds, &b, mw_ui::UiSound::Tab);
        });
        self.switch(luau, names);
        egui::ScrollArea::vertical()
            .id_salt("controller_program")
            .max_height(220.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.text)
                        .code_editor()
                        .char_limit(mw_program::MAX_TEXT)
                        .desired_rows(12)
                        .desired_width(f32::INFINITY),
                );
            });
        ui.weak(tr(if self.luau {
            "ui.controller.help_luau"
        } else {
            "ui.controller.help_sentence"
        }));
        if let Some(message) = &self.message {
            ui.label(message);
        }
        let save_resp = ui.button(tr("ui.controller.save"));
        crate::sfx::push_egui_sound(sounds, &save_resp, mw_ui::UiSound::Click);
        if save_resp.clicked() {
            self.save(names);
        }
    }
}

fn block_name(game: &VoxelGame, names: &dyn Names, at: BlockPos) -> String {
    let def = game.block(at).and_then(|id| game.registry().def(id));
    let key = def.map_or("", |d| d.name.as_str());
    let short = key.strip_prefix("base:").unwrap_or(key);
    names.name(short).unwrap_or(short).to_owned()
}

impl VoxelUi {
    /// 打开控制器窗口；`config` 是这一格现有的设置文本行。
    pub(super) fn show_controller(&mut self, game: &VoxelGame, pos: BlockPos, config: &[String]) {
        self.controller.pos = Some(pos);
        self.controller
            .load(game, &ItemNames::new(self.ui.items()), config);
        self.ui.ui.open_external();
        self.ui.notify(UiAction::Opened);
    }

    /// 发出窗口这一帧排下的设置。
    pub(super) fn apply_controller(&mut self, game: &mut VoxelGame) {
        let Some(pos) = self.controller.pos else {
            return;
        };
        for spec in std::mem::take(&mut self.controller.out) {
            if self.local.online {
                self.local.machine_cmds.push(super::machine::MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: super::machine::KIND_CONFIGURE,
                    item: spec,
                    count: 1,
                });
            } else if let Err(e) = game.configure_pipe(pos, &spec) {
                self.controller.message = Some(e);
            }
        }
    }
}

#[cfg(test)]
mod tests;
