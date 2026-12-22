//! 联机的盘架、机柜、编码终端和供料终端：内容来自服务端，动作发成盘卡命令。

use crate::voxel_ui::VoxelUi;
use mw_items::{ItemId, PlayerInv};
use mw_net::{Carried, DraftNames, GearOp, RemotePage, TerminalView, VaultOp};
use mw_play::VoxelGame;
use mw_ui::{
    CabinetData, CabinetPart, CardGroup, CardRow, DriveDisk, PatternCells, PatternStatus, UiAction,
};

fn disks(game: &VoxelGame, page: &RemotePage) -> Option<Vec<Option<DriveDisk>>> {
    let RemotePage::Drive(list) = page else {
        return None;
    };
    let disk = |d: &mw_net::RemoteDisk| {
        let id = game.items().id(&d.item)?;
        Some(DriveDisk {
            item: id.0,
            name: mw_play::i18n::item_def_name(game.items().get(id)),
            used: d.used,
            cap: d.cap,
            fluid: d.fluid,
        })
    };
    Some(list.iter().map(|d| d.as_ref().and_then(disk)).collect())
}

fn groups(game: &VoxelGame, page: &RemotePage) -> Option<Vec<CardGroup>> {
    let RemotePage::Providers(list) = page else {
        return None;
    };
    let amounts = |named: &mw_net::RemoteNamed| {
        named
            .iter()
            .filter_map(|(k, n)| Some((game.items().id(k)?.0, *n)))
            .collect()
    };
    Some(
        list.iter()
            .map(|g| {
                let key = g.block.strip_prefix("base:").unwrap_or(&g.block);
                let name = game.items().id(key).map_or_else(
                    || key.to_owned(),
                    |id| mw_play::i18n::item_def_name(game.items().get(id)),
                );
                let slots = g
                    .cards
                    .iter()
                    .map(|c| {
                        c.as_ref().map(|c| CardRow {
                            inputs: amounts(&c.inputs),
                            outputs: amounts(&c.outputs),
                        })
                    })
                    .collect();
                CardGroup { name, slots }
            })
            .collect(),
    )
}

fn cabinet(game: &VoxelGame, page: &RemotePage) -> Option<CabinetData> {
    let RemotePage::Cabinet(c) = page else {
        return None;
    };
    let part = |name: &Option<String>| {
        let id = game.items().id(name.as_ref()?)?;
        Some(CabinetPart {
            item: id.0,
            name: mw_play::i18n::item_def_name(game.items().get(id)),
        })
    };
    Some(CabinetData {
        slots: c
            .slots
            .iter()
            .map(|parts| parts.iter().map(part).collect())
            .collect(),
        units: c.units,
        order_slots: c.order_slots,
        power: c.power,
    })
}

/// 背包里第一张空白卡所在的格。
fn blank_slot(game: &VoxelGame, inv: &PlayerInv) -> Option<usize> {
    let blank = game.items().id("vault_rcard_blank")?;
    (0..inv.inv.len()).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == blank))
}

fn names(game: &VoxelGame, cells: &PatternCells) -> DraftNames {
    let cell = |c: Option<(u32, u32)>| c.map(|(k, n)| (game.items().get(ItemId(k)).key.clone(), n));
    DraftNames {
        processing: cells.processing,
        inputs: cells.inputs.map(cell),
        outputs: cells.outputs.map(cell),
    }
}

impl VoxelUi {
    fn page(&self) -> Option<&RemotePage> {
        self.online_terminal.open.as_ref()?.2.page.as_ref()
    }

    /// 网络里加背包里的空白卡。
    fn blanks(&mut self, game: &VoxelGame) -> u64 {
        let bag = self.ui.with_survival(|s| {
            let blank = game.items().id("vault_rcard_blank");
            blank.map_or(0, |id| s.inv.inv.count(id))
        });
        match self.page() {
            Some(RemotePage::Encoder { blanks }) => blanks + u64::from(bag),
            _ => u64::from(bag),
        }
    }

    pub(super) fn open_remote_page(&mut self, game: &VoxelGame, view: &TerminalView) {
        let Some(page) = view.page.as_ref() else {
            return;
        };
        if let Some(d) = disks(game, page) {
            self.ui.ui.open_drive(d);
        } else if let Some(g) = groups(game, page) {
            self.ui.ui.open_providers(g);
        } else if let Some(c) = cabinet(game, page) {
            self.ui.ui.open_cabinet(c);
        } else if let RemotePage::Encoder { blanks } = page {
            let status = PatternStatus {
                blanks: *blanks,
                ..PatternStatus::default()
            };
            self.online_terminal.pattern = status.clone();
            self.ui.ui.open_pattern(game.items(), status);
        }
    }

    /// 新内容到了，换掉开着的窗口里的数据。
    pub(super) fn update_remote_page(&mut self, game: &VoxelGame) {
        let Some(page) = self.page().cloned() else {
            return;
        };
        if let Some(d) = disks(game, &page) {
            self.ui.ui.set_drive_disks(d);
        } else if let Some(g) = groups(game, &page) {
            self.ui.ui.set_card_groups(g);
        } else if let Some(c) = cabinet(game, &page) {
            self.ui.ui.set_cabinet(c);
        } else {
            self.online_terminal.pattern.blanks = self.blanks(game);
            let status = self.online_terminal.pattern.clone();
            self.ui.ui.set_pattern_status(status);
        }
    }

    fn pattern_status(&mut self, game: &VoxelGame, cells: &PatternCells, message: &str) {
        let draft = mw_play::PatternDraft {
            processing: cells.processing,
            inputs: cells.inputs,
            outputs: cells.outputs,
        };
        let status = PatternStatus {
            result: game.pattern_preview(&draft),
            blanks: self.blanks(game),
            message: if message.is_empty() {
                String::new()
            } else {
                mw_ui::i18n::tr(message)
            },
        };
        self.online_terminal.pattern = status.clone();
        self.ui.ui.set_pattern_status(status);
    }

    /// 写卡：本机能看出的问题直接提示，其余发给服务端。
    fn remote_write(&mut self, game: &VoxelGame, at: [i32; 3], cells: &PatternCells) {
        let filled = |c: &[Option<(u32, u32)>]| c.iter().any(Option::is_some);
        let draft = mw_play::PatternDraft {
            processing: cells.processing,
            inputs: cells.inputs,
            outputs: cells.outputs,
        };
        let problem = if cells.processing {
            (!filled(&cells.inputs) || !filled(&cells.outputs)).then_some("ui.pattern.incomplete")
        } else {
            game.pattern_preview(&draft)
                .is_none()
                .then_some("ui.pattern.no_recipe")
        };
        let problem = problem.or_else(|| (self.blanks(game) == 0).then_some("ui.pattern.no_blank"));
        if let Some(message) = problem {
            self.pattern_status(game, cells, message);
            return;
        }
        let blank = self.ui.with_survival(|s| blank_slot(game, s.inv));
        let op = GearOp::CardWrite {
            draft: Box::new(names(game, cells)),
            blank: blank.map(|i| i as u16),
        };
        self.online_terminal.ops.push((at, VaultOp::Gear(op)));
        self.pattern_status(game, cells, "");
    }

    /// 这几种窗口的动作。返回是否处理过。
    pub(super) fn online_page_action(
        &mut self,
        game: &VoxelGame,
        at: [i32; 3],
        action: &UiAction,
    ) -> bool {
        let held = self
            .ui
            .with_survival(|s| s.inv.held().map(|_| s.inv.selected as u16));
        let provider = |ui: &Self, group: usize| match ui.page() {
            Some(RemotePage::Providers(list)) => list.get(group).map(|g| g.pos),
            _ => None,
        };
        let op = match action {
            UiAction::PatternEdit(cells) => {
                self.pattern_status(game, cells, "");
                None
            }
            UiAction::PatternWrite(cells) => {
                self.remote_write(game, at, cells);
                None
            }
            UiAction::DriveEject { slot } => Some(GearOp::RackEject { bay: *slot as u8 }),
            UiAction::DriveInsert { slot } => held.map(|h| GearOp::RackInsert {
                slot: h,
                bay: *slot as u8,
                disk: Carried::default(),
            }),
            UiAction::PatternPut { group, slot } => {
                provider(self, *group)
                    .zip(held)
                    .map(|(provider, h)| GearOp::CardInsert {
                        provider,
                        card: *slot as u8,
                        slot: h,
                        stack: Carried::default(),
                    })
            }
            UiAction::CabinetClick { slot } => Some(GearOp::CabinetClick {
                socket: *slot as u8,
                slot: held,
                part: Carried::default(),
            }),
            UiAction::PatternTake { group, slot } => {
                provider(self, *group).map(|provider| GearOp::CardEject {
                    provider,
                    card: *slot as u8,
                })
            }
            _ => return false,
        };
        if let Some(op) = op {
            self.online_terminal.ops.push((at, VaultOp::Gear(op)));
        }
        true
    }
}
