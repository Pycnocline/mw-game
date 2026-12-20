//! 桌面端世界、背包、叠加层与设置的落盘入口，所有失败同时写入诊断日志与 HUD 通知队列。

use super::Play;
use mw_play::SaveNotice;
use mw_telemetry::Level;
use mw_ui::i18n::{tr, tr_args};

fn save_message(notice: &SaveNotice) -> String {
    match notice {
        SaveNotice::Migrated(Some(path)) => tr_args("desk.save.migrated", &[("backup", path)]),
        SaveNotice::Migrated(None) => tr("desk.save.migrated_no_backup"),
        SaveNotice::RolledBack(e) => tr_args("desk.save.rolled_back", &[("error", e)]),
        SaveNotice::Quarantined(file) => tr_args("desk.save.quarantined", &[("file", file)]),
        SaveNotice::CleanupFailed(e) => tr_args("desk.save.cleanup_failed", &[("error", e)]),
        SaveNotice::MissingBlock(block) => tr_args("desk.save.missing_block", &[("block", block)]),
        SaveNotice::ReadProblem(e) => tr_args("desk.save.read_problem", &[("error", e)]),
        SaveNotice::EvictionFailed(e) => {
            let detail = match e {
                mw_save::SaveError::Io(err) => err.to_string(),
                other => other.to_string(),
            };
            tr_args("desk.save.eviction_failed", &[("error", &detail)])
        }
        SaveNotice::AutosaveFailed(e) => tr_args("desk.save.autosave_failed", &[("error", e)]),
        SaveNotice::DormantPack(pack) => tr_args("desk.save.dormant_pack", &[("pack", pack)]),
    }
}

impl Play {
    /// 在宿主端按当前语言渲染，让首帧前和游玩中的存档告警共用同一条路径。
    pub(super) fn show_save_notices(&mut self, notices: Vec<SaveNotice>) {
        for notice in notices {
            let level = match notice {
                SaveNotice::Migrated(_) => Level::Info,
                SaveNotice::EvictionFailed(_) | SaveNotice::AutosaveFailed(_) => Level::Error,
                _ => Level::Warn,
            };
            let msg = save_message(&notice);
            crate::diag::log(level, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
    }

    /// 设置立刻落盘，失败写入诊断日志并推入 HUD 通知队列。
    pub(super) fn save_settings_now(&mut self) {
        if let Err(e) = crate::storage::save_settings(&self.vui.ui.ui.settings) {
            crate::diag::log(Level::Warn, "voxel_app", &e);
            eprintln!("{e}");
            self.push_notice(e);
        }
    }

    /// 保存世界、玩家背包与叠加状态；任一失败均推送进 HUD 通知队列。
    pub(super) fn save(&mut self) {
        self.save_snapshot(true);
    }

    /// 自动存档：世界交给后台写盘线程，不等落盘。
    pub(super) fn save_auto(&mut self) {
        self.save_snapshot(false);
    }

    fn save_snapshot(&mut self, durable: bool) -> bool {
        if self.net.is_some() {
            return true;
        }
        let saved = if durable {
            self.game.save()
        } else {
            self.game.save_async()
        };
        if let Err(e) = saved {
            let msg = tr_args("desk.save.failed", &[("error", &e)]);
            crate::diag::log(Level::Error, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
            // 容器保存失败时不得单独覆盖背包或创建退出备份。
            return false;
        }
        if let Err(e) = self.vui.save() {
            crate::diag::log(Level::Error, "voxel_app", &e);
            eprintln!("{e}");
            self.push_notice(e);
            return false;
        }
        let mut saved = true;
        for e in self.overlay.save() {
            crate::diag::log(Level::Error, "voxel_app", &e);
            self.push_notice(e);
            saved = false;
        }
        for e in self.overlay.save_vitals(&self.game) {
            crate::diag::log(Level::Error, "voxel_app", &e);
            self.push_notice(e);
            saved = false;
        }
        saved
    }

    /// 正常退出世界时存档并尽力创建一次滚动备份，失败写入日志与 HUD 队列，不阻塞退出。
    pub(super) fn save_on_exit(&mut self) {
        if let Some(session) = &self.net {
            session.disconnect();
            return;
        }
        if !self.save_snapshot(true) {
            return;
        }
        let Some(dir) = self.world.as_deref() else {
            return;
        };
        let stamp = crate::storage::unique_backup_stamp(dir, "b");
        if let Err(e) = mw_save::backup::create_backup(dir, stamp, 5) {
            let msg = tr_args("desk.save.backup_failed", &[("error", &e.to_string())]);
            crate::diag::log(Level::Warn, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::i18n::{default_localizer, with_override, Locale};

    #[test]
    fn save_notices_use_the_active_language_and_keep_details() {
        let mut loc = default_localizer();
        loc.set_locale(Locale::parse("en_us").unwrap());
        with_override(loc, || {
            let cases = [
                (SaveNotice::Migrated(Some("path-1".into())), "path-1"),
                (SaveNotice::Migrated(None), "Save upgraded."),
                (SaveNotice::RolledBack("error-2".into()), "error-2"),
                (SaveNotice::Quarantined("data-3".into()), "data-3"),
                (SaveNotice::CleanupFailed("error-4".into()), "error-4"),
                (SaveNotice::MissingBlock("mod:test".into()), "mod:test"),
                (SaveNotice::ReadProblem("file-5".into()), "file-5"),
                (
                    SaveNotice::EvictionFailed(std::io::Error::other("error-6").into()),
                    "error-6",
                ),
                (SaveNotice::AutosaveFailed("error-7".into()), "error-7"),
                (SaveNotice::DormantPack("farm".into()), "farm"),
            ];
            for (notice, detail) in cases {
                let text = save_message(&notice);
                assert!(text.contains(detail), "{text}");
                assert!(!text.starts_with("desk.") && text.is_ascii(), "{text}");
            }
        });
    }
}
