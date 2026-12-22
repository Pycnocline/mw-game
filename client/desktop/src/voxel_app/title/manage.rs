//! 标题菜单世界管理动作处理：打开指定世界、重命名、复制、备份、恢复与删除。

use super::TitleScene;
use crate::storage;
use crate::voxel_app::shell::{fresh_seed, Launch};
use mw_ui::TitleAction;

impl TitleScene {
    pub(super) fn open_world(&mut self, slug: &str) -> Option<Launch> {
        match storage::selected_world_dir(slug) {
            Ok(dir) => Some(Launch::Local {
                dir: Some(dir),
                seed: fresh_seed(),
                profile: mw_play::WorldProfile::stable(),
                packs: None,
                is_new: false,
                expedition: false,
            }),
            Err(reason) => {
                let msg = mw_ui::i18n::tr_args(
                    "desk.title.open_failed",
                    &[("slug", slug), ("error", &reason)],
                );
                self.title.set_status(Some(msg.clone()));
                self.notice = Some(msg);
                None
            }
        }
    }

    pub(super) fn manage_world(&mut self, action: TitleAction) {
        if let TitleAction::OpenTrial { id } = action {
            self.notice = Some(mw_ui::i18n::tr("desk.trial.building"));
            self.trial = Some(id);
            return;
        }
        if action == TitleAction::OpenSaveFolder {
            if let Err(e) = storage::open_save_folder() {
                self.title.set_status(None);
                self.notice = Some(e);
            }
            return;
        }
        const KEEP_BACKUPS: usize = 5;
        let res: Result<(String, Option<String>), String> = match action {
            TitleAction::RenameWorld { slug, new_name } => {
                storage::world_location(&slug).and_then(|(parent, _)| {
                    mw_save::manage::rename_world(&parent, &slug, &slug, Some(&new_name))
                        .map(|()| {
                            (
                                mw_ui::i18n::tr_args("desk.title.renamed", &[("name", &new_name)]),
                                Some(slug),
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.rename_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                })
            }
            TitleAction::CopyWorld { slug } => storage::copy_world_slug(&slug).map(|dst| {
                (
                    mw_ui::i18n::tr_args("desk.title.copied", &[("name", &dst)]),
                    Some(dst),
                )
            }),
            TitleAction::BackupWorld { slug } => {
                storage::world_location(&slug).and_then(|(_, dir)| {
                    let stamp = storage::unique_backup_stamp(&dir, "b");
                    mw_save::backup::create_backup(&dir, stamp, KEEP_BACKUPS)
                        .map(|name| {
                            (
                                mw_ui::i18n::tr_args(
                                    "desk.title.backup_created",
                                    &[("name", &name)],
                                ),
                                Some(slug),
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.backup_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                })
            }
            TitleAction::RestoreBackup { slug, backup } => {
                storage::world_location(&slug).and_then(|(_, dir)| {
                    let stamp = storage::unique_backup_stamp(&dir, "pre-restore");
                    mw_save::backup::restore_backup(&dir, &backup, stamp)
                        .map(|pre| {
                            (
                                mw_ui::i18n::tr_args(
                                    "desk.title.restored",
                                    &[("backup", &backup), ("snapshot", &pre)],
                                ),
                                Some(slug),
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.restore_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                })
            }
            TitleAction::DeleteWorld { slug, confirm_slug } => storage::world_location(&slug)
                .and_then(|(parent, _)| {
                    mw_save::manage::delete_world(&parent, &slug, &confirm_slug)
                        .map(|()| {
                            (
                                mw_ui::i18n::tr_args("desk.title.deleted", &[("name", &slug)]),
                                None,
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.delete_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                }),
            _ => return,
        };
        self.title.set_worlds(storage::world_entries());
        match res {
            Ok((msg, select)) => {
                if let Some(s) = select {
                    self.title.set_selected_world(&s);
                }
                self.title.set_status(Some(msg));
                self.notice = None;
            }
            Err(err) => {
                self.title.set_status(Some(err.clone()));
                self.notice = Some(err);
            }
        }
    }
}
