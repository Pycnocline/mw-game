//! “继续上次游戏”：从最近的存档开始逐个试，第一个打得开的进游戏，跳过了哪些告诉玩家。

use super::shell::{fresh_seed, App, Scene, Shell};
use super::Play;
use std::path::PathBuf;
use winit::event_loop::ActiveEventLoop;

impl App {
    pub(super) fn start_latest(
        &mut self,
        events: &ActiveEventLoop,
        shell: Shell,
        candidates: Vec<PathBuf>,
        mut skipped_notice: Option<String>,
    ) {
        let mut cur_shell = shell;
        let mut failures: Vec<String> = Vec::new();
        for dir in candidates {
            let name = dir.file_name().and_then(|n| n.to_str()).map_or_else(
                || mw_ui::i18n::tr("desk.shell.save_fallback"),
                str::to_owned,
            );
            match Play::open(
                cur_shell,
                Some(dir),
                fresh_seed(),
                mw_play::WorldProfile::stable(),
                None,
                self.tier,
                false,
                false,
            ) {
                Ok(mut play) => {
                    let mut notes = Vec::new();
                    if let Some(skip) = skipped_notice.take() {
                        notes.push(skip);
                    }
                    if !failures.is_empty() {
                        let sep = mw_ui::i18n::tr("desk.shell.list_sep");
                        let list = failures.join(&sep);
                        let msg = mw_ui::i18n::tr_args(
                            "desk.shell.skipped_unopenable",
                            &[("list", &list)],
                        );
                        crate::diag::log(mw_telemetry::Level::Warn, "voxel_app", &msg);
                        eprintln!("{msg}");
                        notes.push(msg);
                    }
                    for note in notes {
                        play.set_notice(note);
                    }
                    self.scene = Some(Scene::Play(Box::new(play)));
                    return;
                }
                Err((returned_shell, err)) => {
                    let msg = format!("{name}: {err}");
                    crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &msg);
                    eprintln!("{msg}");
                    failures.push(msg);
                    cur_shell = returned_shell;
                }
            }
        }
        let mut summary = Vec::new();
        if let Some(skip) = skipped_notice {
            summary.push(skip);
        }
        let sep = mw_ui::i18n::tr("desk.shell.list_sep");
        if !failures.is_empty() {
            let list = failures.join(&sep);
            summary.push(mw_ui::i18n::tr_args(
                "desk.shell.no_continue_detail",
                &[("list", &list)],
            ));
        } else if summary.is_empty() {
            summary.push(mw_ui::i18n::tr("desk.title.no_continue"));
        }
        self.back_to_title(events, cur_shell, summary.join(&sep));
    }
}
