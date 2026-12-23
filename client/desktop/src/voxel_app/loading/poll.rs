//! 加载页后台消息消费、窗口线程分步准备与 `App` 侧场景切换。

use super::state::{remove_incomplete_dir, LoadStep};
use super::worker::{PreparedWorld, WorkerJob, WorkerMsg};
use super::{LoadingOutcome, LoadingRequest, LoadingScene};
use crate::storage;
use crate::voxel_app::shaders;
use crate::voxel_app::shell::{App, Launch, Scene, Shell};
use mw_ui::loading_screen::LoadingPhase;
use std::sync::mpsc::TryRecvError;
use winit::event_loop::ActiveEventLoop;

impl LoadingScene {
    /// 窗口隐藏时也持续消费后台进度，恢复可见时直接显示最新阶段。
    pub(in crate::voxel_app) fn poll_background(&mut self) -> Option<LoadingOutcome> {
        if self.aborted {
            return None;
        }
        if let Some(err) = self.drain_worker() {
            return Some(LoadingOutcome::Failed(err));
        }
        match self.step_window_work() {
            Ok(done) => done,
            Err(err) => {
                self.cancel();
                Some(LoadingOutcome::Failed(err))
            }
        }
    }

    pub(super) fn drain_worker(&mut self) -> Option<String> {
        let (mut disconnected, mut failed, mut prepared) = (false, None, None);
        let coord_id = self.coord.active_id().unwrap_or(0);
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(WorkerMsg::Phase { job_id, phase }) if job_id == self.job_id => {
                        self.coord.on_phase(coord_id, phase);
                    }
                    Ok(WorkerMsg::CreatedDir { job_id, dir }) if job_id == self.job_id => {
                        self.coord.record_created_dir(coord_id, dir);
                    }
                    Ok(WorkerMsg::Detail { job_id, text }) if job_id == self.job_id => {
                        self.coord.on_detail(coord_id, text);
                    }
                    Ok(WorkerMsg::Prepared {
                        job_id,
                        prepared: world,
                    }) if job_id == self.job_id => {
                        prepared = Some(*world);
                        break;
                    }
                    Ok(WorkerMsg::Failed { job_id, error }) if job_id == self.job_id => {
                        failed = Some(error);
                        break;
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if let Some(err) = failed {
            let _ = self.rx.take();
            let _ = self.prepared.take();
            remove_incomplete_dir(self.coord.fail(coord_id).as_deref());
            return Some(err);
        }
        if let Some(world) = prepared {
            self.apply_prepared(coord_id, world);
        } else if disconnected && self.prepared.is_none() {
            let _ = self.rx.take();
            remove_incomplete_dir(self.coord.fail(coord_id).as_deref());
            return Some(mw_ui::i18n::tr("desk.title.no_continue"));
        }
        None
    }

    fn apply_prepared(&mut self, coord_id: u64, world: PreparedWorld) {
        self.rx = None;
        self.settings = world.settings.clone();
        storage::apply_locale(&self.settings.locale);
        self.prepared = Some(world);
        self.coord.on_prepared(coord_id);
    }

    pub(super) fn step_window_work(&mut self) -> Result<Option<LoadingOutcome>, String> {
        match self.coord.step {
            LoadStep::PrepareAudio => {
                if let Some(p) = self.prepared.as_mut() {
                    let mut overlay = crate::overlay::Overlay::new(p.world.clone());
                    let hosted = p.hosted.is_some();
                    if hosted {
                        overlay.net = Some(crate::overlay::NetHudState::connecting());
                    } else {
                        overlay.load_home(&mut p.game);
                    }
                    overlay.start_audio_with_device(
                        crate::voxel_pack::pack_dir(),
                        p.settings.output_device.as_deref(),
                    );
                    if !hosted {
                        overlay.load_vitals(&mut p.game);
                    }
                    let vui = crate::voxel_ui::VoxelUi::in_world(&p.game)?;
                    self.overlay = Some(overlay);
                    self.vui = Some(vui);
                    self.coord
                        .advance_step(LoadStep::PrepareShaders, LoadingPhase::PrepareShaders);
                }
            }
            LoadStep::PrepareShaders => {
                if let Some(p) = self.prepared.as_ref() {
                    let s = shaders::Shaders::start(
                        &mut self.shell.gpu,
                        &p.game,
                        self.tier,
                        p.settings.shaders,
                    )?;
                    crate::voxel_view::fit_fog(&mut self.shell.gpu, p.radius_h);
                    self.shaders = Some(s);
                    self.coord
                        .advance_step(LoadStep::PrepareChunks, LoadingPhase::PrepareChunks);
                }
            }
            LoadStep::PrepareChunks => {
                if let Some(p) = self.prepared.as_mut() {
                    // 区块由会话送来，进去之后边走边收，和联机一样。
                    if p.hosted.is_some() {
                        self.coord.finish_ready(self.coord.active_id().unwrap_or(0));
                        return Ok(Some(LoadingOutcome::Ready));
                    }
                    let mut update = p.game.loading_stream_step();
                    self.shell.gpu.follow(p.game.player().camera().eye);
                    if let Some((voxels, device)) = self.shell.gpu.voxels() {
                        for key in update.removed.drain(..) {
                            voxels.remove(key.map(i64::from));
                        }
                        voxels.upload(device, &update.meshes);
                    }
                    let r = p.game.loading_readiness();
                    self.coord.on_chunk_progress(r.done, r.total);
                    if r.ready {
                        self.coord.finish_ready(self.coord.active_id().unwrap_or(0));
                        return Ok(Some(LoadingOutcome::Ready));
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }
}

impl App {
    /// 将标题页的本地启动请求翻译为后台加载任务，分配全局单调 `job_id`。
    pub(in crate::voxel_app) fn start_loading_launch(&mut self, shell: Shell, launch: Launch) {
        let job = match launch {
            Launch::Local {
                dir,
                seed,
                profile,
                packs,
                is_new,
                preset,
            } if is_new || dir.is_none() => WorkerJob::Create {
                dir,
                seed,
                profile,
                packs,
                preset,
            },
            Launch::Local {
                dir: Some(dir),
                seed,
                profile,
                packs,
                preset,
                ..
            } => WorkerJob::ExistingLocal {
                dir,
                seed,
                profile,
                packs,
                preset,
            },
            Launch::OpenWorld { slug } => WorkerJob::OpenWorld { slug },
            Launch::Continue => WorkerJob::Continue,
            _ => return,
        };
        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);
        let req = LoadingRequest {
            job_id,
            job,
            tier: self.tier,
        };
        self.scene = Some(Scene::Loading(Box::new(LoadingScene::new(shell, req))));
    }

    /// 统一处理加载场景退出结果（前台事件与后台轮询共用）。
    pub(in crate::voxel_app) fn finish_loading(
        &mut self,
        events: &ActiveEventLoop,
        mut loading: Box<LoadingScene>,
        outcome: LoadingOutcome,
    ) {
        match outcome {
            LoadingOutcome::Ready => {
                let play = loading.finish_ready();
                self.scene = Some(Scene::Play(Box::new(play)));
            }
            LoadingOutcome::Failed(err) => {
                loading.cancel();
                self.back_to_title(events, loading.into_shell(), err);
            }
            LoadingOutcome::Cancelled => {
                self.show_title(events, loading.into_shell());
            }
        }
    }
}
