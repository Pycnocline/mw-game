//! 面件与直插方块的设置窗口：按现有设置摆表单，应用时换回设置文本。
//!
//! 写入走 `VoxelGame::configure_pipe`，与联机共用同一套文本。联机时窗口的现值都由服务端给。

use super::VoxelUi;

mod apply;
mod rules;

use mw_items::ItemId;
use mw_play::sorter_api::cover::{parse_cover, parse_inline, CoverTarget, CoverWant, InlineWant};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{FormChoice, FormField, UiAction};
use mw_world::BlockPos;
pub(super) use rules::CoverRules;

/// 窗口对应的是什么，应用时按它解读各字段。
#[derive(Clone, Debug)]
pub(super) enum FormTarget {
    Cover(CoverTarget),
    Inline(BlockPos, &'static str),
}

const DIRS: [&str; 2] = ["push", "pull"];
const MODES: [&str; 3] = ["topup", "exact", "keep"];
const SOURCES: [&str; 3] = ["stock", "progress", "working"];
const LIST_CAP: usize = 9;
/// 推送件怎么筛物品：手选名单或规则卡片。
const FILTERS: [&str; 2] = ["list", "rule"];
const EXITS: usize = 5;

fn choice(label: &str, prefix: &str, names: &[&str], current: &str) -> FormField {
    FormField::Choice {
        label: tr(label),
        options: names.iter().map(|n| tr(&format!("{prefix}.{n}"))).collect(),
        at: names.iter().position(|n| *n == current).unwrap_or(0),
    }
}

fn number(label: &str, value: u32, min: u32, max: u32) -> FormField {
    FormField::Number {
        label: tr(label),
        value: value.clamp(min, max),
        min,
        max,
    }
}

/// `cover_push_t2` 之类的级别后缀。
fn tier(item: &str) -> u8 {
    item.rsplit_once("_t")
        .and_then(|(_, t)| t.parse().ok())
        .unwrap_or(0)
}

impl VoxelUi {
    /// 手持面件右键了一个面：单机按现有设置摆表单；联机先向服务端查现值，到了再开窗。
    pub(super) fn open_cover(&mut self, game: &mut VoxelGame, target: CoverTarget) {
        if self.local.online {
            self.local.cover_query = Some((target, false));
        } else {
            let lines = game.pipe_config(target.pos);
            self.show_cover(target, &lines);
        }
    }

    /// 要向服务端查询的面件位置，每次登记只给一次。
    pub fn take_cover_query(&mut self) -> Option<BlockPos> {
        let (target, sent) = self.local.cover_query.as_mut()?;
        (!std::mem::replace(sent, true)).then_some(target.pos)
    }

    /// 服务端内容到了。是在等的那一格就按其中的现值开面件窗口并返回 `true`。
    pub fn cover_arrived(&mut self, pos: BlockPos, data: Option<&[u8]>) -> Result<bool, String> {
        if !self.cover_waiting(pos) {
            return Ok(false);
        }
        let Some((target, _)) = self.local.cover_query.take() else {
            return Ok(false);
        };
        let lines = mw_play::PipeWindow::split_covers(data.unwrap_or_default())?.0;
        self.show_cover(target, &lines);
        Ok(true)
    }

    /// 查询失败：不开面件窗口。
    pub fn cover_failed(&mut self, pos: BlockPos) {
        if self.cover_waiting(pos) {
            self.local.cover_query = None;
        }
    }

    fn cover_waiting(&self, pos: BlockPos) -> bool {
        matches!(&self.local.cover_query, Some((t, true)) if t.pos == pos)
    }

    /// `lines` 是这一格现有的设置文本行。
    fn show_cover(&mut self, target: CoverTarget, lines: &[String]) {
        let current = lines
            .iter()
            .filter_map(|l| parse_cover(l))
            .find(|c| c.face == target.face)
            .and_then(|c| c.want);
        let dir = |pull: bool| DIRS[usize::from(pull)];
        let dir_field = |pull| choice("ui.cover.dir", "ui.cover.dir", &DIRS, dir(pull));
        let items_field = |items: Vec<ItemId>, cap| FormField::Items {
            label: tr("ui.cover.items"),
            items,
            cap,
        };
        let reg = self.ui.items();
        let ids =
            |keys: &[&str]| -> Vec<ItemId> { keys.iter().filter_map(|k| reg.id(k)).collect() };
        let item = target.item.as_str();
        let mut rule = None;
        let fields = if item.starts_with("cover_push") {
            let (pull, keys) = match &current {
                Some(CoverWant::Push { pull, keys, .. }) => (*pull, ids(keys)),
                Some(CoverWant::PushRule { pull, rule: r, .. }) => {
                    rule = Some((*r).to_owned());
                    (*pull, Vec::new())
                }
                _ => (false, Vec::new()),
            };
            let filter = choice(
                "ui.cover.filter",
                "ui.cover.filter",
                &FILTERS,
                FILTERS[usize::from(rule.is_some())],
            );
            vec![dir_field(pull), filter, items_field(keys, LIST_CAP)]
        } else if item.starts_with("cover_pump") {
            let pull = matches!(current, Some(CoverWant::Pump { pull: true, .. }));
            vec![dir_field(pull)]
        } else if item == "cover_meter" {
            let (pull, mode, n, keys) = match &current {
                Some(CoverWant::Meter { pull, mode, n, key }) => (*pull, *mode, *n, ids(&[key])),
                _ => (false, MODES[0], 1, Vec::new()),
            };
            vec![
                dir_field(pull),
                choice("ui.cover.mode", "ui.cover.mode", &MODES, mode),
                number("ui.cover.count", n, 1, 999),
                items_field(keys, 1),
            ]
        } else if item == "cover_signal" {
            let source = match current {
                Some(CoverWant::Signal(s)) => s,
                _ => SOURCES[0],
            };
            vec![choice(
                "ui.cover.source",
                "ui.cover.source",
                &SOURCES,
                source,
            )]
        } else if item == "cover_readout" {
            Vec::new()
        } else {
            let need = match current {
                Some(CoverWant::Switch(n)) => u32::from(n),
                _ => 1,
            };
            vec![number("ui.cover.threshold", need, 0, 15)]
        };
        let title = tr_args(
            "ui.cover.title",
            &[("face", &tr(&format!("ui.cover.face.{}", target.face)))],
        );
        self.local.cover_rule = rule;
        self.show_form(title, fields, true, FormTarget::Cover(target));
    }

    /// 直插方块的窗口：`config` 是这一格现有的设置文本行。
    pub(super) fn show_inline(&mut self, pos: BlockPos, device: &'static str, config: &[String]) {
        let reg = self.ui.items();
        let mut allow: Vec<ItemId> = Vec::new();
        let mut shares = Vec::new();
        let mut count = 0;
        for want in config.iter().filter_map(|l| parse_inline(l)) {
            match want {
                InlineWant::Allow(keys) => {
                    allow = keys.iter().filter_map(|k| reg.id(k)).collect();
                }
                InlineWant::Count(_, n) => count = n,
                InlineWant::Share(s) => shares = s,
            }
        }
        let list = FormField::Items {
            label: tr("ui.cover.items"),
            items: allow,
            cap: LIST_CAP,
        };
        let fields = match device {
            "base:inline_splitter" => (0..EXITS)
                .map(|i| FormField::Number {
                    label: tr_args("ui.list.row.exit", &[("n", &(i + 1).to_string())]),
                    value: u32::from(shares.get(i).copied().unwrap_or(1)),
                    min: 1,
                    max: 16,
                })
                .collect(),
            "base:inline_regulator" => vec![list, number("ui.cover.count", count, 0, 64)],
            _ => vec![list],
        };
        let title = tr(&format!(
            "ui.inline.title.{}",
            &device["base:inline_".len()..]
        ));
        self.show_form(title, fields, false, FormTarget::Inline(pos, device));
    }

    fn show_form(
        &mut self,
        title: String,
        fields: Vec<FormField>,
        removable: bool,
        target: FormTarget,
    ) {
        let listed = fields.iter().flat_map(|f| match f {
            FormField::Items { items, .. } => items.clone(),
            _ => Vec::new(),
        });
        let bag = &self.ui.player().inv;
        let held = (0..bag.len()).filter_map(|i| bag.get(i).map(|s| s.item));
        let mut candidates: Vec<ItemId> = Vec::new();
        for id in held.chain(listed) {
            if !candidates.contains(&id) {
                candidates.push(id);
            }
        }
        self.ui.ui.open_form(title, fields, candidates, removable);
        self.form_at = Some(target);
        self.ui.notify(UiAction::Opened);
    }

    /// 表单点了应用或取下：换成设置文本写进去，返回给玩家看的提示。
    pub fn apply_form(&mut self, game: &mut VoxelGame, form: FormChoice) -> String {
        let Some(target) = self.form_at.take() else {
            return String::new();
        };
        if let Some(note) = self.open_cover_rules(&target, &form) {
            return note;
        }
        let (pos, specs) = match self.form_specs(&target, &form) {
            Ok(specs) => specs,
            Err(note) => return note,
        };
        self.write_specs(game, pos, specs)
    }

    /// 把设置文本写进那一格：单机面件走背包核对，其余直接写；联机交给宿主发命令。
    fn write_specs(&mut self, game: &mut VoxelGame, pos: BlockPos, specs: Vec<String>) -> String {
        for spec in specs {
            if self.local.online {
                self.local.machine_cmds.push(super::machine::MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: super::machine::KIND_CONFIGURE,
                    item: spec,
                    count: 1,
                });
            } else {
                let result = if spec.starts_with(mw_play::sorter_api::cover::COVER_PREFIX) {
                    self.ui
                        .with_survival(|s| game.configure_held(s, pos, &spec))
                } else {
                    game.configure_pipe(pos, &spec)
                };
                if let Err(e) = result {
                    return tr_args("desk.vui.sorter_failed", &[("err", &e)]);
                }
            }
        }
        tr("desk.vui.sorter_applied")
    }
}
