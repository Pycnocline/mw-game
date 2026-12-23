//! 世界加载后台工作线程：候选扫描、存档校验、建档准备、玩法包与世界装配。
//!
//! 本模块不接触窗口句柄或图形设备，严格遵守决策 0003。

pub(super) mod continue_flow;

use super::super::open::open_game_with_progress;
use super::super::shell::fresh_seed;
use super::state::NewDirGuard;
use crate::storage;
use crate::voxel_app::hosting::{self, Hosted, Route};
use mw_play::{OpenStage, VoxelGame};
use mw_ui::loading_screen::LoadingPhase;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// 后台加载请求。
#[derive(Clone)]
pub(in crate::voxel_app) enum WorkerJob {
    Create {
        dir: Option<PathBuf>,
        seed: i64,
        profile: mw_play::WorldProfile,
        packs: Option<mw_ui::PackSelection>,
        preset: Option<&'static str>,
    },
    OpenWorld {
        slug: String,
    },
    Continue,
    ExistingLocal {
        dir: PathBuf,
        seed: i64,
        profile: mw_play::WorldProfile,
        packs: Option<mw_ui::PackSelection>,
        preset: Option<&'static str>,
    },
}

/// 后台装配完成、等待窗口线程收尾界面/音频/着色器/首批区块的世界对象。
///
/// 字段顺序重要：`game` 必须排在 `created_guard` 之前，确保释放时先关闭存档句柄，
/// 再由 `NewDirGuard::drop` 清理本次新建但尚未交接的半成品目录。
pub(super) struct PreparedWorld {
    pub world: Option<PathBuf>,
    pub settings: mw_ui::Settings,
    pub radius_h: i32,
    pub game: VoxelGame,
    /// 本地宿主开的世界；排在守卫之前，关好了才清理目录。
    pub hosted: Option<Hosted>,
    pub notes: Vec<String>,
    pub created_guard: Option<NewDirGuard>,
}

/// 后台向窗口线程发送的消息，每条都带 `job_id` 以丢弃过期结果。
pub(super) enum WorkerMsg {
    Phase {
        job_id: u64,
        phase: LoadingPhase,
    },
    CreatedDir {
        job_id: u64,
        dir: PathBuf,
    },
    Detail {
        job_id: u64,
        text: Option<String>,
    },
    Prepared {
        job_id: u64,
        prepared: Box<PreparedWorld>,
    },
    Failed {
        job_id: u64,
        error: String,
    },
}

/// 启动后台加载任务并返回非阻塞消息接收端。
pub(super) fn spawn_worker(
    job_id: u64,
    job: WorkerJob,
    cancel: Arc<AtomicBool>,
    created_slot: Arc<Mutex<Option<PathBuf>>>,
) -> Receiver<WorkerMsg> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name(format!("mw-load-{job_id}"))
        .spawn(move || run_worker(job_id, job, cancel, created_slot, tx))
        .expect("spawn world loading worker");
    rx
}

pub(super) fn send_phase(tx: &Sender<WorkerMsg>, job_id: u64, phase: LoadingPhase) {
    let _ = tx.send(WorkerMsg::Phase { job_id, phase });
}

pub(super) fn send_failed(tx: &Sender<WorkerMsg>, job_id: u64, error: String) {
    let _ = tx.send(WorkerMsg::Failed { job_id, error });
}

pub(super) fn is_cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Acquire)
}

pub(super) fn finish_single(
    job_id: u64,
    cancel: &AtomicBool,
    tx: &Sender<WorkerMsg>,
    guard: Option<NewDirGuard>,
    res: Result<Option<PreparedWorld>, String>,
) {
    match res {
        Ok(Some(mut prepared)) => {
            // 将守卫直接移入 `prepared`：无论是此处取消、`tx.send` 因接收端已释放返回 `Err`，
            // 还是消息进入通道缓冲区后被 `rx` 丢弃，都会先 drop `game` 再删掉新建半成品目录。
            prepared.created_guard = guard;
            if is_cancelled(cancel) {
                drop(prepared);
                return;
            }
            if let Err(err) = tx.send(WorkerMsg::Prepared {
                job_id,
                prepared: Box::new(prepared),
            }) {
                // 显式释放被拒收的消息（内部 `NewDirGuard` 负责删除新建目录）。
                drop(err);
            }
        }
        Ok(None) => {}
        Err(err) => send_failed(tx, job_id, err),
    }
}

fn run_worker(
    job_id: u64,
    job: WorkerJob,
    cancel: Arc<AtomicBool>,
    created_slot: Arc<Mutex<Option<PathBuf>>>,
    tx: Sender<WorkerMsg>,
) {
    let mut guard = NewDirGuard::new(created_slot);
    let mut emit = |phase| send_phase(&tx, job_id, phase);
    match job {
        WorkerJob::Create {
            dir,
            seed,
            profile,
            packs,
            preset,
        } => {
            if is_cancelled(&cancel) {
                return;
            }
            emit(LoadingPhase::PrepareDir);
            let target = dir.or_else(storage::new_world_dir);
            let existed = target.as_ref().is_some_and(|d| d.exists());
            if let Some(d) = target.as_ref().filter(|_| !existed) {
                guard.arm(d.clone());
                let _ = tx.send(WorkerMsg::CreatedDir {
                    job_id,
                    dir: d.clone(),
                });
            }
            let res = prepare_one(
                job_id, target, seed, profile, packs, preset, true, &cancel, &mut emit,
            );
            finish_single(job_id, &cancel, &tx, Some(guard), res);
        }
        WorkerJob::OpenWorld { slug } => {
            if is_cancelled(&cancel) {
                return;
            }
            emit(LoadingPhase::ValidateSave);
            let dir = match storage::selected_world_dir(&slug) {
                Ok(d) => d,
                Err(reason) => {
                    let msg = mw_ui::i18n::tr_args(
                        "desk.title.open_failed",
                        &[("slug", &slug), ("error", &reason)],
                    );
                    send_failed(&tx, job_id, msg);
                    return;
                }
            };
            let res = prepare_one(
                job_id,
                Some(dir),
                fresh_seed(),
                mw_play::WorldProfile::stable(),
                None,
                None,
                false,
                &cancel,
                &mut emit,
            );
            finish_single(job_id, &cancel, &tx, None, res);
        }
        WorkerJob::ExistingLocal {
            dir,
            seed,
            profile,
            packs,
            preset,
        } => {
            let res = prepare_one(
                job_id,
                Some(dir),
                seed,
                profile,
                packs,
                preset,
                false,
                &cancel,
                &mut emit,
            );
            finish_single(job_id, &cancel, &tx, None, res);
        }
        WorkerJob::Continue => continue_flow::run_continue(job_id, &cancel, &tx),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn prepare_one(
    _job_id: u64,
    world: Option<PathBuf>,
    seed: i64,
    profile: mw_play::WorldProfile,
    packs: Option<mw_ui::PackSelection>,
    preset: Option<&'static str>,
    is_create: bool,
    cancel: &AtomicBool,
    on_phase: &mut dyn FnMut(LoadingPhase),
) -> Result<Option<PreparedWorld>, String> {
    if is_cancelled(cancel) {
        return Ok(None);
    }
    on_phase(LoadingPhase::LoadPacks);
    let settings = storage::load_settings().0;
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let (budget, view_cfg) = super::super::pacing::requested_view(&settings);
    let radius_h = view_cfg.radius_h;
    if is_cancelled(cancel) {
        return Ok(None);
    }
    let route = hosting::route(world.as_deref(), hosting::wanted());
    let ready = |(game, hosted, notes)| PreparedWorld {
        world: None,
        settings: settings.clone(),
        radius_h,
        game,
        hosted: Some(hosted),
        notes,
        created_guard: None,
    };
    if let Some(opened) = hosting::open_existing(&route, &models, &view_cfg, budget)? {
        return Ok(Some(ready(opened)));
    }
    let mut game = open_game_with_progress(
        &models,
        world.clone(),
        seed,
        view_cfg.clone(),
        profile,
        packs,
        budget,
        preset,
        &mut |stage| {
            on_phase(match stage {
                OpenStage::SavePrepare if is_create => LoadingPhase::PrepareDir,
                OpenStage::SavePrepare => LoadingPhase::ValidateSave,
                OpenStage::PackRegistry => LoadingPhase::RegisterBlocks,
                OpenStage::WorldLoad => LoadingPhase::LoadWorld,
            });
        },
    )?;
    if is_cancelled(cancel) {
        return Ok(None);
    }
    if let Route::Create(dir) = route {
        hosting::hand_over(game, &dir)?;
        let opened = hosting::open(dir, &models, view_cfg, budget)?;
        return Ok(Some(ready(opened)));
    }
    game.set_manual_autosave(true);
    game.set_background_save()?;
    Ok(Some(PreparedWorld {
        world,
        settings,
        radius_h,
        game,
        hosted: None,
        notes: Vec::new(),
        created_guard: None,
    }))
}
