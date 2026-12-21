//! 机器窗口内容的文字：准星信息行与联机窗口共用，状态与原因只在这里翻成中文。

use mw_factory_host::{MachineWindow, WindowState};

/// 停摆原因的文字，`reason` 是 [`MachineWindow::reason`] 的编码。
fn paused_text(reason: u8) -> String {
    let key = match reason {
        1 => "play.factory.wait.overvoltage",
        2 => "play.factory.wait.tier",
        3 => "play.factory.wait.no_supply",
        4 => "play.factory.wait.short",
        5 => "play.factory.wait.port_limit",
        6 => "play.factory.wait.overload",
        7 => "play.factory.wait.remote_full",
        8 => "play.factory.wait.terminal_full",
        _ => "play.factory.wait.none",
    };
    crate::i18n::tr(key)
}

/// 闲置原因的文字。`item` 把物品键换成显示名。
fn idle_text(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> String {
    let named = |key: &str| {
        let name = item(&w.reason_item);
        crate::i18n::tr_args(key, &[("name", &name)])
    };
    match w.reason {
        2 => crate::i18n::tr("play.factory.block.tier_low"),
        3 => named("play.factory.block.missing_input"),
        4 => named("play.factory.block.output_full"),
        5 => crate::i18n::tr("play.factory.block.slots_busy"),
        6 => crate::i18n::tr("play.factory.block.missing_fluid"),
        7 => crate::i18n::tr("play.factory.block.fluid_full"),
        8 => crate::i18n::tr("play.factory.block.switched_off"),
        _ => crate::i18n::tr("play.factory.block.no_order"),
    }
}

/// 机器状态的一行字：运行中、暂停（原因）、空闲（原因）。
pub fn status_text(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> String {
    if let Some(power) = w.meter {
        let now = power.to_string();
        return crate::i18n::tr_args("play.factory.meter", &[("now", &now)]);
    }
    match w.state {
        WindowState::Running => crate::i18n::tr("play.factory.running"),
        WindowState::Paused => {
            let reason = paused_text(w.reason);
            crate::i18n::tr_args("play.factory.paused", &[("reason", &reason)])
        }
        WindowState::Idle => {
            let reason = idle_text(w, item);
            crate::i18n::tr_args("play.factory.idle", &[("reason", &reason)])
        }
    }
}

/// 最靠前批次的进度行；没有批次为 `None`。
pub fn progress_text(w: &MachineWindow) -> Option<String> {
    (w.progress.1 > 0).then(|| {
        let (cur, total) = (w.progress.0.to_string(), w.progress.1.to_string());
        crate::i18n::tr_args(
            "play.look.furnace.progress",
            &[("cur", &cur), ("total", &total)],
        )
    })
}
