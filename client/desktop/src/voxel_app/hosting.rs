//! 用本地宿主开单人世界：本进程里开一个权威服务，画面这边和联机走同一条路。
//!
//! 开发开关 `MW_LOCAL_HOST=1` 决定新建的世界用不用它，默认不用。开着时打开旧单机的世界，
//! 会先复制一份再进，原来的不动。交给过本地宿主的世界不管开关如何都由它打开，
//! 因为两边各存一份玩家数据，轮流打开会对不上。

use super::Play;
use mw_local_host::{Backup, HostConfig, LocalHost, Problem};
use mw_net::{NetSession, RemoteChunkSource};
use mw_play::VoxelGame;
use mw_telemetry::Level;
use mw_ui::i18n::tr_args;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// 退出备份保留几份，和旧单机一样。
const KEEP: usize = 5;

/// 一个已经开好的本地世界。先断会话，再收宿主。
pub(super) struct Hosted {
    pub(super) session: NetSession,
    pub(super) host: LocalHost,
}

/// 这个存档该怎么开。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Route {
    /// 旧单机。
    Classic,
    /// 旧单机的装配流程建好新世界，再交给本地宿主。
    Create(PathBuf),
    /// 直接用本地宿主开。
    Hosted(PathBuf),
    /// 复制一份，用本地宿主开副本。
    Copy(PathBuf),
}

/// 开发开关是否打开。
pub(super) fn wanted() -> bool {
    std::env::var("MW_LOCAL_HOST").is_ok_and(|v| v == "1")
}

pub(super) fn route(world: Option<&Path>, wanted: bool) -> Route {
    let Some(dir) = world else {
        return Route::Classic;
    };
    if mw_local_host::is_hosted(dir) {
        Route::Hosted(dir.to_owned())
    } else if !wanted {
        Route::Classic
    } else if dir.join("world.txt").exists() {
        Route::Copy(dir.to_owned())
    } else {
        Route::Create(dir.to_owned())
    }
}

/// 把刚建好的世界写到盘上关掉，交给本地宿主。
pub(super) fn hand_over(mut game: VoxelGame, dir: &Path) -> Result<(), String> {
    game.save()?;
    drop(game);
    mw_local_host::mark_hosted(dir)
}

/// 复制一份旧单机的世界并交给本地宿主，返回副本目录和要告诉玩家的话。
pub(super) fn copy(dir: &Path) -> Result<(PathBuf, String), String> {
    let bad = || format!("bad world directory {}", dir.display());
    let root = dir.parent().ok_or_else(bad)?;
    let slug = dir.file_name().and_then(|n| n.to_str()).ok_or_else(bad)?;
    let twin = (1..)
        .map(|n| format!("{slug}-hosted-{n}"))
        .find(|s| !root.join(s).exists())
        .ok_or_else(bad)?;
    let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
    let shown = meta.records.get(mw_save::manage::RECORD_DISPLAY_NAME);
    let name = tr_args(
        "desk.host.copy_name",
        &[("name", shown.map_or(slug, String::as_str))],
    );
    mw_save::manage::copy_world(root, slug, &twin, Some(&name)).map_err(|e| e.to_string())?;
    let to = root.join(twin);
    if let Err(e) = mw_local_host::mark_hosted(&to) {
        let _ = std::fs::remove_dir_all(&to);
        return Err(e);
    }
    Ok((to, tr_args("desk.host.copied", &[("name", &name)])))
}

/// 画面这边的世界、宿主和会话，以及要告诉玩家的话。
pub(super) type Opened = (VoxelGame, Hosted, Vec<String>);

/// 按 `route` 打开已有的世界或它的副本。要走旧单机装配流程的返回 `None`。
pub(super) fn open_existing(
    route: &Route,
    models: &mw_scene::voxel::models::Models,
    view: &mw_stream::StreamConfig,
    budget: mw_play::ThreadBudget,
) -> Result<Option<Opened>, String> {
    match route {
        Route::Classic | Route::Create(_) => Ok(None),
        Route::Hosted(dir) => open(dir.clone(), models, view.clone(), budget).map(Some),
        Route::Copy(from) => {
            let (dir, note) = copy(from)?;
            let mut opened = open(dir.clone(), models, view.clone(), budget).inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&dir);
            })?;
            opened.2.push(note);
            Ok(Some(opened))
        }
    }
}

/// 开服并让本机玩家连上，返回画面这边的世界。
pub(super) fn open(
    dir: PathBuf,
    models: &mw_scene::voxel::models::Models,
    view: mw_stream::StreamConfig,
    budget: mw_play::ThreadBudget,
) -> Result<Opened, String> {
    let host = LocalHost::open(HostConfig::new(dir))?;
    let packs = mw_play::pack_config_from_requirements(host.requirements())?;
    let (source, wanted) = RemoteChunkSource::pair();
    let game = VoxelGame::open_remote_with_budget(
        models,
        source.clone(),
        glam::Vec3::ZERO,
        view,
        packs,
        budget,
    )?;
    let session =
        NetSession::connect_local(host.owner_config(), game.registry_arc(), source, wanted);
    Ok((game, Hosted { session, host }, Vec::new()))
}

impl Play {
    /// 接上已经开好的本地世界。
    pub(super) fn attach(&mut self, hosted: Hosted) {
        self.net = Some(hosted.session);
        self.host = Some(hosted.host);
        self.vui.set_hosted(true);
        self.last_loaded_sync = Instant::now() - super::remote::LOADED_SYNC_INTERVAL;
    }

    /// 每帧：跟着暂停菜单停走，把自动存档和推进的问题告诉玩家。
    pub(super) fn tend_host(&mut self) {
        let (Some(host), Some(session)) = (&self.host, &self.net) else {
            return;
        };
        let paused = self.vui.ui.paused();
        if host.is_paused() != paused {
            host.set_paused(session, paused);
        }
        let problems = host.take_problems();
        self.tell_problems(problems);
    }

    /// 手机切到后台：停住世界。回来后由 [`Self::tend_host`] 按菜单状态恢复。
    pub(super) fn halt_host(&mut self) {
        if let (Some(host), Some(session)) = (&self.host, &self.net) {
            host.set_paused(session, true);
        }
    }

    /// 立刻存档。不是本地宿主的世界返回 `false`。
    pub(super) fn save_host(&mut self) -> bool {
        let Some(host) = &self.host else {
            return false;
        };
        let failed = host.save().err();
        self.tell_problems(failed.into_iter().collect());
        true
    }

    /// 存档、备份并关掉本地世界。不是本地宿主的世界返回 `false`。
    pub(super) fn close_host(&mut self) -> bool {
        let Some(host) = self.host.take() else {
            return false;
        };
        let stamp = crate::storage::unique_backup_stamp(host.dir(), "b");
        let problems = host.close(self.net.take(), Some(Backup { stamp, keep: KEEP }));
        self.tell_problems(problems);
        true
    }

    fn tell_problems(&mut self, problems: Vec<Problem>) {
        for problem in problems {
            let (level, msg) = match problem {
                Problem::Save(e) => (Level::Error, tr_args("desk.save.failed", &[("error", &e)])),
                Problem::Stopped(e) => {
                    (Level::Error, tr_args("desk.host.stopped", &[("error", &e)]))
                }
                Problem::Backup(e) => (
                    Level::Warn,
                    tr_args("desk.save.backup_failed", &[("error", &e)]),
                ),
            };
            crate::diag::log(level, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
    }
}

#[cfg(test)]
mod tests;
