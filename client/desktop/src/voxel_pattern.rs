//! 工艺卡编码终端和供料终端与游戏之间的接线。

use crate::voxel_ui::VoxelUi;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, PatternDraft, PatternError, TerminalPage, VoxelGame};
use mw_ui::{CardGroup, CardRow, PatternCells, PatternStatus, UiAction};
use mw_world::BlockPos;

/// 开着的工艺卡窗口。
#[derive(Clone, Debug)]
pub(crate) enum CardWindow {
    Encoder(BlockPos),
    /// 各组对应的方块位置，顺序与界面一致。
    Providers(BlockPos, Vec<BlockPos>),
}

fn draft(c: &PatternCells) -> PatternDraft {
    PatternDraft {
        processing: c.processing,
        inputs: c.inputs,
        outputs: c.outputs,
    }
}

fn groups(game: &mut VoxelGame, term: BlockPos) -> (Vec<BlockPos>, Vec<CardGroup>) {
    game.pattern_providers(term)
        .into_iter()
        .map(|p| {
            let slots = p
                .cards
                .into_iter()
                .map(|c| {
                    c.map(|c| CardRow {
                        inputs: c.inputs,
                        outputs: c.outputs,
                    })
                })
                .collect();
            (
                p.pos,
                CardGroup {
                    name: p.name,
                    slots,
                },
            )
        })
        .unzip()
}

/// 背包里第一张空白卡所在的格。
fn blank_slot(game: &VoxelGame, inv: &PlayerInv) -> Option<usize> {
    let blank = game.items().id("vault_rcard_blank")?;
    (0..inv.inv.len()).find(|&i| inv.inv.get(i).is_some_and(|s| s.item == blank))
}

impl VoxelUi {
    /// 位置是编码终端或供料终端就打开对应窗口。终端没联网时不打开。
    pub(crate) fn open_card_window(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let page = game.terminal_page(pos);
        if page == TerminalPage::Stock {
            return false;
        }
        if !game.terminal_online(pos) {
            return true;
        }
        if page == TerminalPage::Encoder {
            let status = self.encoder_status(game, pos, Default::default());
            self.ui.ui.open_pattern(game.items(), status);
            self.cards = Some(CardWindow::Encoder(pos));
        } else {
            let (at, view) = groups(game, pos);
            self.ui.ui.open_providers(view);
            self.cards = Some(CardWindow::Providers(pos, at));
        }
        self.ui.notify(UiAction::Opened);
        true
    }

    fn encoder_status(
        &mut self,
        game: &mut VoxelGame,
        term: BlockPos,
        mut status: PatternStatus,
    ) -> PatternStatus {
        let bag = self.ui.with_survival(|s| {
            let blank = game.items().id("vault_rcard_blank");
            blank.map_or(0, |id| s.inv.inv.count(id))
        });
        status.blanks = game.pattern_blanks(term) + u64::from(bag);
        status
    }

    fn write_card(&mut self, game: &mut VoxelGame, term: BlockPos, cells: &PatternCells) {
        let in_bag = self.ui.with_survival(|s| blank_slot(game, s.inv));
        let message = match game.pattern_write(term, &draft(cells), in_bag.is_some()) {
            Ok((card, from_bag)) => {
                let rest = self.ui.with_survival(|s| {
                    if let Some(i) = in_bag.filter(|_| from_bag && s.mode == Mode::Survival) {
                        s.inv.inv.take_from(i, 1);
                    }
                    s.give_all([card])
                });
                for st in rest {
                    game.throw_stack(st);
                }
                "ui.pattern.written"
            }
            Err(PatternError::NoBlank) => "ui.pattern.no_blank",
            Err(PatternError::NoRecipe) => "ui.pattern.no_recipe",
            Err(PatternError::Incomplete) => "ui.pattern.incomplete",
        };
        let status = PatternStatus {
            result: game.pattern_preview(&draft(cells)),
            message: mw_ui::i18n::tr(message),
            ..PatternStatus::default()
        };
        let status = self.encoder_status(game, term, status);
        self.ui.ui.set_pattern_status(status);
    }

    fn put_card(&mut self, game: &mut VoxelGame, at: BlockPos, slot: usize) {
        let held: Option<ItemStack> = self.ui.with_survival(|s| s.inv.held());
        if held.is_some_and(|h| game.pattern_insert(at, slot, h)) {
            self.ui.with_survival(|s| {
                let selected = s.inv.selected;
                s.inv.inv.take_from(selected, 1);
            });
        }
    }

    pub(crate) fn card_action(&mut self, game: &mut VoxelGame, action: &UiAction) {
        let Some(window) = self.cards.clone() else {
            return;
        };
        match (window, action) {
            (CardWindow::Encoder(term), UiAction::PatternEdit(cells)) => {
                let status = PatternStatus {
                    result: game.pattern_preview(&draft(cells)),
                    ..PatternStatus::default()
                };
                let status = self.encoder_status(game, term, status);
                self.ui.ui.set_pattern_status(status);
            }
            (CardWindow::Encoder(term), UiAction::PatternWrite(cells)) => {
                self.write_card(game, term, cells);
            }
            (CardWindow::Providers(term, at), UiAction::PatternPut { group, slot }) => {
                if let Some(&pos) = at.get(*group) {
                    self.put_card(game, pos, *slot);
                }
                self.refresh_providers(game, term);
            }
            (CardWindow::Providers(term, at), UiAction::PatternTake { group, slot }) => {
                if let Some(card) = at.get(*group).and_then(|&p| game.pattern_eject(p, *slot)) {
                    let rest = self.ui.with_survival(|s| s.give_all([card]));
                    for st in rest {
                        game.throw_stack(st);
                    }
                }
                self.refresh_providers(game, term);
            }
            _ => {}
        }
    }

    fn refresh_providers(&mut self, game: &mut VoxelGame, term: BlockPos) {
        let (at, view) = groups(game, term);
        self.ui.ui.set_card_groups(view);
        self.cards = Some(CardWindow::Providers(term, at));
    }
}

#[cfg(test)]
mod tests;
