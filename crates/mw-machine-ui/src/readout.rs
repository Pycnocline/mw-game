//! 状态性质和一行读数。

use mw_machine::{BatchView, Block, Status};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::machine::Tone;
use mw_ui::machine_recipe::RecipePick;

pub(crate) fn tone(status: Status) -> Tone {
    match status {
        Status::Running => Tone::Running,
        Status::Idle(Block::NoOrder | Block::MissingInput(_) | Block::MissingFluid(_)) => {
            Tone::Waiting
        }
        Status::Idle(Block::SlotsBusy) => Tone::Running,
        Status::Idle(Block::Switched) => Tone::Quiet,
        Status::Paused(_)
        | Status::Idle(
            Block::TierTooLow | Block::OutputFull(_) | Block::FluidFull(_) | Block::Unserved,
        ) => Tone::Blocked,
    }
}

/// 最靠前批次的用时、按它折算的每分钟件数和功率。配方表里查不到这条时只报用时。
pub(crate) fn line(batch: Option<&BatchView>, pick: Option<&RecipePick>) -> String {
    let Some(b) = batch.filter(|b| b.duration_ms > 0) else {
        return tr("ui.machine.readout_idle");
    };
    let secs = format!("{:.1}", b.duration_ms as f64 / 1000.0);
    let recipe = pick.and_then(|p| p.options.iter().find(|o| o.id == b.recipe_id));
    let Some(recipe) = recipe else {
        return tr_args("ui.machine.readout_time", &[("secs", &secs)]);
    };
    let made: u64 = recipe.outputs.iter().map(|&(_, n)| u64::from(n)).sum();
    let rate = made as f64 * 60_000.0 / b.duration_ms as f64;
    tr_args(
        "ui.machine.readout",
        &[
            ("secs", &secs),
            ("rate", &format!("{rate:.0}")),
            ("power", &b.power.to_string()),
        ],
    )
}
