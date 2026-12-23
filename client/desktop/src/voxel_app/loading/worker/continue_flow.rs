//! 继续游戏候选扫描与逐个回退逻辑（在后台线程运行）。

use super::{is_cancelled, prepare_one, send_failed, send_phase, WorkerMsg};
use crate::storage;
use crate::voxel_app::shell::fresh_seed;
use mw_ui::loading_screen::LoadingPhase;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

type OpenOneFn<'a> = dyn Fn(
        PathBuf,
        &AtomicBool,
        &mut dyn FnMut(LoadingPhase),
    ) -> Result<Option<super::PreparedWorld>, String>
    + 'a;

/// 可注入的候选扫描与打开函数，供单元测试模拟 5 秒延迟与坏档回退。
pub(in crate::voxel_app::loading) struct ContinueHooks<'a> {
    pub scan: &'a dyn Fn() -> (Vec<PathBuf>, Vec<(String, String)>),
    pub open_one: &'a OpenOneFn<'a>,
}

pub(super) fn run_continue(job_id: u64, cancel: &AtomicBool, tx: &Sender<WorkerMsg>) {
    let hooks = ContinueHooks {
        scan: &storage::continue_candidates,
        open_one: &|dir, cancel, on_phase| {
            prepare_one(
                job_id,
                Some(dir),
                fresh_seed(),
                mw_play::WorldProfile::stable(),
                None,
                None,
                false,
                cancel,
                on_phase,
            )
        },
    };
    run_continue_with(job_id, cancel, tx, &hooks);
}

pub(in crate::voxel_app::loading) fn run_continue_with(
    job_id: u64,
    cancel: &AtomicBool,
    tx: &Sender<WorkerMsg>,
    hooks: &ContinueHooks<'_>,
) {
    if is_cancelled(cancel) {
        return;
    }
    send_phase(tx, job_id, LoadingPhase::ScanSaves);
    let (candidates, skipped) = (hooks.scan)();
    let skipped_notice = storage::format_skipped_notice(&skipped);
    if is_cancelled(cancel) {
        return;
    }
    if candidates.is_empty() {
        let msg = skipped_notice.unwrap_or_else(|| mw_ui::i18n::tr("desk.title.no_continue"));
        send_failed(tx, job_id, msg);
        return;
    }
    let mut failures = Vec::new();
    for (idx, dir) in candidates.into_iter().enumerate() {
        if is_cancelled(cancel) {
            return;
        }
        if idx > 0 {
            let _ = tx.send(WorkerMsg::Detail {
                job_id,
                text: Some(mw_ui::i18n::tr("ui.loading.retrying")),
            });
        }
        let name = dir.file_name().and_then(|n| n.to_str()).map_or_else(
            || mw_ui::i18n::tr("desk.shell.save_fallback"),
            str::to_owned,
        );
        let mut emit = |phase| send_phase(tx, job_id, phase);
        match (hooks.open_one)(dir, cancel, &mut emit) {
            Ok(Some(mut prepared)) => {
                if is_cancelled(cancel) {
                    return;
                }
                let notes = build_continue_notes(skipped_notice, &failures);
                prepared.notes.extend(notes);
                let _ = tx.send(WorkerMsg::Prepared {
                    job_id,
                    prepared: Box::new(prepared),
                });
                return;
            }
            Ok(None) => return,
            Err(err) => {
                let msg = format!("{name}: {err}");
                crate::diag::log(mw_telemetry::Level::Error, "voxel_app", &msg);
                eprintln!("{msg}");
                failures.push(msg);
            }
        }
    }
    send_failed(
        tx,
        job_id,
        build_continue_failure(skipped_notice, &failures),
    );
}

pub(in crate::voxel_app::loading) fn build_continue_notes(
    skipped_notice: Option<String>,
    failures: &[String],
) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(skip) = skipped_notice {
        notes.push(skip);
    }
    if !failures.is_empty() {
        let sep = mw_ui::i18n::tr("desk.shell.list_sep");
        let list = failures.join(&sep);
        let msg = mw_ui::i18n::tr_args("desk.shell.skipped_unopenable", &[("list", &list)]);
        crate::diag::log(mw_telemetry::Level::Warn, "voxel_app", &msg);
        eprintln!("{msg}");
        notes.push(msg);
    }
    notes
}

pub(in crate::voxel_app::loading) fn build_continue_failure(
    skipped_notice: Option<String>,
    failures: &[String],
) -> String {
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
    summary.join(&sep)
}
