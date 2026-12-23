//! 砂床窗口：把 `mw-play` 的砂床换成窗口内容，把窗口动作交回去，开炉后按游戏时间播铜水。

use super::VoxelUi;
use mw_play::casting::rules::{self, reach, tin_permille, Alloy, Pour, Stop, H, LAYOUTS, SPOUT, W};
use mw_play::casting::{CastingBlock, CastingEdit};
use mw_play::VoxelGame;
use mw_ui::casting::{flow_seconds, CastCell, CastingCmd, CastingView};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;

/// 开着的砂床窗口。
pub(super) struct Open {
    at: BlockPos,
    /// 刚浇的一炉与它开始的游戏时刻。
    poured: Option<(Pour, u64)>,
}

fn index((x, y): rules::Cell) -> u16 {
    u16::from(y) * u16::from(W) + u16::from(x)
}

/// 一炉的结果说给玩家听的话，以及是不是坏消息。
fn verdict(p: &Pour) -> (&'static str, bool) {
    if p.done() {
        return ("ui.casting.done", false);
    }
    let key = match (p.full, p.alloy, p.flow.stop) {
        (true, Alloy::Soft, _) => "ui.casting.soft",
        (true, ..) => "ui.casting.brittle",
        (_, _, Stop::Cold) => "ui.casting.cold",
        (_, _, Stop::Empty) => "ui.casting.empty",
        (_, _, Stop::Spread) => "ui.casting.unlinked",
    };
    (key, true)
}

impl VoxelUi {
    /// 右键了砂床就开窗。
    pub(super) fn open_requested_casting(&mut self, game: &mut VoxelGame) {
        let Some(at) = game.take_casting_request() else {
            return;
        };
        self.casting = Some(Open { at, poured: None });
        let view = self.casting_view(game, at, None);
        self.ui.ui.open_casting(view);
        self.ui.notify(UiAction::Opened);
    }

    /// 执行窗口里的一个动作。
    pub fn apply_casting(&mut self, game: &mut VoxelGame, cmd: CastingCmd) {
        let Some(at) = self.casting.as_ref().map(|o| o.at) else {
            return;
        };
        let tin = game.casting_bed(at).tin;
        let edit = match cmd {
            CastingCmd::Dig(cell, open) => CastingEdit::Dig(cell, open),
            CastingCmd::Tab(i) => CastingEdit::Layout(i),
            CastingCmd::Tin(more) if more => CastingEdit::Tin(tin + 1),
            CastingCmd::Tin(_) => CastingEdit::Tin(tin.saturating_sub(1)),
            CastingCmd::Smooth => CastingEdit::Smooth,
            CastingCmd::Recall => CastingEdit::Recall,
            CastingCmd::Pour => {
                let now = game.clock_ms();
                let out = self.ui.with_survival(|s| game.pour_casting(at, s));
                if let (Ok(p), Some(open)) = (out, self.casting.as_mut()) {
                    open.poured = Some((p, now));
                }
                return;
            }
        };
        if game.edit_casting(at, edit) {
            if let Some(open) = self.casting.as_mut() {
                open.poured = None;
            }
        }
    }

    /// 每帧刷新开着的窗口；砂床没了就关掉。
    pub(super) fn refresh_casting(&mut self, game: &mut VoxelGame) {
        let Some(open) = self.casting.take() else {
            return;
        };
        if !self.ui.ui.casting_open() {
            game.close_casting(open.at);
            return;
        }
        if !game.is_casting_bed(open.at) {
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return;
        }
        let seconds = open.poured.as_ref().map(|(p, from)| {
            let passed = game.clock_ms().saturating_sub(*from) as f32 / 1000.0;
            (p, passed)
        });
        let view = self.casting_view(game, open.at, seconds);
        self.ui.ui.show_casting(view, seconds.map_or(0.0, |s| s.1));
        self.casting = Some(open);
    }

    fn casting_view(
        &mut self,
        game: &VoxelGame,
        at: BlockPos,
        poured: Option<(&Pour, f32)>,
    ) -> CastingView {
        let bed = game.casting_bed(at);
        let layout = bed.layout();
        let cells = (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .map(|c| match () {
                _ if layout.mold_at(c).is_some() => CastCell::Mold,
                _ if c == SPOUT || bed.cut().get(c) => CastCell::Channel,
                _ => CastCell::Sand,
            })
            .collect();
        let permille = tin_permille(layout.copper, bed.tin);
        let percent = |v: u32| ((v + 5) / 10).to_string();
        let block = self.ui.with_survival(|s| game.casting_block(at, s));
        let flow: Vec<_> = poured
            .map(|(p, _)| p.flow.order.iter().map(|(c, d)| (index(*c), *d)).collect())
            .unwrap_or_default();
        let mut lines = vec![
            tr_args(
                "ui.casting.pot",
                &[
                    ("used", &(bed.cut().count() + 1).to_string()),
                    ("free", &spare(&bed).to_string()),
                    ("far", &reach(permille).to_string()),
                ],
            ),
            tr_args(
                "ui.casting.advice",
                &[
                    ("lo", &percent(layout.good.0)),
                    ("hi", &percent(layout.good.1)),
                ],
            ),
        ];
        let mut warn = false;
        match poured {
            Some((p, passed)) if passed >= flow_seconds(&flow) => {
                let (key, bad) = verdict(p);
                lines.push(tr(key));
                warn = bad;
            }
            Some(_) => lines.push(tr("ui.casting.pouring")),
            None => {
                if let Some(why) = block {
                    lines.push(tr(match why {
                        CastingBlock::NoFire => "ui.casting.no_fire",
                        CastingBlock::NoMetal => "ui.casting.no_metal",
                    }));
                    warn = true;
                }
            }
        }
        let pouring = poured.is_some_and(|(_, t)| t < flow_seconds(&flow));
        CastingView {
            width: W,
            cells,
            tabs: LAYOUTS
                .iter()
                .map(|l| tr(&format!("ui.casting.layout.{}", l.key)))
                .collect(),
            tab: bed.layout_index(),
            tin: tr_args(
                "ui.casting.mix",
                &[
                    ("copper", &layout.copper.to_string()),
                    ("tin", &bed.tin.to_string()),
                    ("percent", &percent(permille)),
                ],
            ),
            lines,
            warn,
            learned: game.casting_learned(bed.layout_index()),
            ready: block.is_none() && !pouring,
            flow,
        }
    }
}

/// 除去铸模要用的，一锅料还能灌几格槽。
fn spare(bed: &rules::Bed) -> u32 {
    let molds: u32 = bed.layout().molds.iter().map(|m| m.size()).sum();
    bed.layout().pot.saturating_sub(molds)
}
