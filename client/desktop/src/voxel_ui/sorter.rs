//! 分拣管名单窗口：第一行是入口过滤，之后每个出口一行。
//!
//! 窗口只摆名单；写入走 `VoxelGame::configure_pipe`，与联机共用 `mw_play::filter_item`、
//! `mw_play::list_item` 编码的设置文本。

use super::VoxelUi;
use mw_items::ItemId;
use mw_play::sorter_api::cover::{inline_item, parse_inline, InlineWant};
use mw_play::{
    filter_item, list_item, parse_rule, rule_item, VoxelGame, FILTER_PREFIX, LIST_PREFIX,
};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{ListChoice, ListRow, UiAction};
use mw_world::BlockPos;

/// 一份名单至多几项，与引擎一致：分拣管 6 项，筛管 9 项。
const CAP: usize = 6;
const FILTER_CAP: usize = 9;

/// 分拣管至多这么多出口行，对应引擎的出口序号上限。
const MAX_EXITS: usize = 5;

const INLINE_FILTER: &str = "base:inline_filter";

impl VoxelUi {
    /// 右键分拣管：把现有设置摆成行，候选是背包里有的物品种类和已在名单里的物品。
    pub(super) fn open_sorter(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        let config = game.pipe_config(pos);
        self.show_sorter(game, pos, &config);
    }

    /// 摆出名单页：`config` 是这一格现有的设置文本行（单机读本机，联机由服务端给）。
    pub(super) fn show_sorter(&mut self, game: &VoxelGame, pos: BlockPos, config: &[String]) {
        // 打开别的名单页：上一次没应用的面件规则作废。
        self.local.cover_rules_at = None;
        if game.is_route_node(pos) {
            return self.show_route(game, pos, config);
        }
        if game.is_controller(pos) {
            return self.show_controller(game, pos, config);
        }
        // 直插过滤器和入口过滤一样是一行名单加规则卡片，走同一张名单页。
        let device = game.inline_device(pos);
        let inline_filter = device == Some(INLINE_FILTER);
        if let Some(device) = device.filter(|_| !inline_filter) {
            return self.show_inline(pos, device, config);
        }
        let filter_pipe = inline_filter || game.is_filter_pipe(pos);
        let exits = if filter_pipe {
            0
        } else {
            game.sorter_exits(pos).min(MAX_EXITS)
        };
        let items = self.ui.items();
        let lookup =
            |keys: &str| -> Vec<ItemId> { keys.split(',').filter_map(|k| items.id(k)).collect() };
        let mut rows = vec![ListRow {
            label: tr("ui.list.row.filter"),
            items: Vec::new(),
            rule: None,
        }];
        rows.extend((0..exits).map(|i| ListRow {
            label: tr_args("ui.list.row.exit", &[("n", &(i + 1).to_string())]),
            items: Vec::new(),
            rule: None,
        }));
        for line in config {
            if let Some((exit, rule)) = parse_rule(line) {
                let at = exit.map_or(0, |e| usize::from(e) + 1);
                if let Some(row) = rows.get_mut(at) {
                    row.rule = Some(rule.to_owned());
                }
            } else if let Some(keys) = line.strip_prefix(FILTER_PREFIX) {
                rows[0].items = lookup(keys);
            } else if let Some(InlineWant::Allow(keys)) = parse_inline(line) {
                rows[0].items = lookup(&keys.join(","));
            } else if let Some((exit, keys)) = line
                .strip_prefix(LIST_PREFIX)
                .and_then(|r| r.split_once(':'))
            {
                if let Some(row) = exit.parse::<usize>().ok().and_then(|e| rows.get_mut(e + 1)) {
                    row.items = lookup(keys);
                }
            }
        }
        let mut candidates: Vec<ItemId> = Vec::new();
        let bag = &self.ui.player().inv;
        let listed = rows.iter().flat_map(|r| r.items.iter().copied());
        let held = (0..bag.len()).filter_map(|i| bag.get(i).map(|s| s.item));
        for id in held.chain(listed) {
            if !candidates.contains(&id) {
                candidates.push(id);
            }
        }
        self.ui.ui.open_list(
            tr(if inline_filter {
                "ui.inline.title.filter"
            } else if filter_pipe {
                "ui.list.title.filter"
            } else {
                "ui.list.title.sorter"
            }),
            rows,
            candidates
                .iter()
                .map(|&id| (id, items.get(id).key.clone()))
                .collect(),
            if filter_pipe { FILTER_CAP } else { CAP },
        );
        // 直插过滤器只收卡片规则。
        if !inline_filter {
            self.ui.ui.allow_list_code();
        }
        self.sorter_at = Some((pos, exits));
        self.ui.notify(UiAction::Opened);
    }

    /// 名单页点了“应用”：入口过滤和各出口名单逐条写进这一格，返回给玩家看的提示。
    pub fn apply_lists(&mut self, game: &mut VoxelGame, choice: ListChoice) -> String {
        if let Some(note) = self.apply_cover_rules(game, &choice) {
            return note;
        }
        let Some((pos, exits)) = self.sorter_at.take() else {
            return String::new();
        };
        let inline_filter = game.inline_device(pos) == Some(INLINE_FILTER);
        let items = self.ui.items();
        let keys = |row: &[ItemId]| -> Vec<String> {
            row.iter().map(|&i| items.get(i).key.clone()).collect()
        };
        for (i, row) in choice.rows.iter().enumerate().take(exits + 1) {
            let names = keys(row);
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let exit = i.checked_sub(1).map(|n| n as u8);
            let spec = if let Some(Some(rule)) = choice.rules.get(i) {
                rule_item(exit, rule)
            } else if inline_filter {
                inline_item(&InlineWant::Allow(names))
            } else if i == 0 {
                filter_item(&names)
            } else {
                list_item((i - 1) as u8, &names)
            };
            if self.local.online {
                // 联机：交给宿主发 Configure 命令，服务端核对并落地。
                self.local.machine_cmds.push(super::machine::MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: super::machine::KIND_CONFIGURE,
                    item: spec,
                    count: 1,
                });
            } else if let Err(e) = game.configure_pipe(pos, &spec) {
                return tr_args("desk.vui.sorter_failed", &[("err", &e)]);
            }
        }
        if let Some(row) = choice.code {
            let exit = row.checked_sub(1).map(|n| n as u8);
            let rule = choice.rules.get(row).and_then(Option::as_deref);
            self.show_script(pos, exit, rule);
        }
        tr("desk.vui.sorter_applied")
    }
}
