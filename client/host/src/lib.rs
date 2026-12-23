//! 本地宿主：在本进程里开一个权威服务，供本机玩家的客户端连接，单人世界用。
//!
//! [`LocalHost`] 独占一份存档：拿着存档锁和房主的票据，管推进线程、自动存档、暂停和退出。
//! 世界规则全在 `mw-network` 的权威服务里，和独立服务端是同一套；客户端仍经 `mw-net` 的
//! 会话收发，不直接碰服务端状态。不认识窗口、画面和玩法界面。
//!
//! 退出顺序固定：断开会话并等它的线程结束，停推进，存档，等权威线程结束，备份，放开存档锁。
//! 正常退出调用 [`LocalHost::close`]；直接丢弃时走同一顺序，只是没有会话和备份，错误写到标准错误。
#![warn(missing_docs)]

mod cheats;
mod ticker;
mod world;

pub use cheats::{load_cheats, save_cheats};
pub use world::{is_hosted, mark_hosted};

use cheats::Switch;
use mw_migrate::SaveLock;
use mw_net::{LocalConfig, NetSession, PackRequirements};
use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService, OWNER};
use mw_world::BlockPos;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use ticker::Ticker;

/// 开一个本地世界要的设置。
#[derive(Clone, Debug)]
pub struct HostConfig {
    /// 存档目录，世界要已经建好。
    pub dir: PathBuf,
    /// 房主的显示名。
    pub name: String,
    /// 自动存档间隔，只算没暂停的时间。
    pub autosave: Duration,
}

impl HostConfig {
    /// 默认设置：名字 `player`，30 秒存一次。
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            name: "player".into(),
            autosave: Duration::from_secs(30),
        }
    }
}

/// 运行中出的问题，由界面告诉玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// 存档没写成。盘上仍是上一次的，内容会在下一次存档时再写。
    Save(String),
    /// 世界推进出错，已停住不再走。自动存档照常。
    Stopped(String),
    /// 退出备份没做成，存档本身已经写好。
    Backup(String),
}

/// 退出时的备份：`stamp` 是备份编号，`keep` 是保留份数（0 不裁剪）。
#[derive(Clone, Copy, Debug)]
pub struct Backup {
    /// 备份编号，同一个世界里不能重复。
    pub stamp: u64,
    /// 最多保留几份。
    pub keep: usize,
}

/// 本进程里的一个单人世界。
pub struct LocalHost {
    dir: PathBuf,
    service: Arc<AuthorityService>,
    ticket: [u8; 32],
    ticker: Option<Ticker>,
    /// 最后才放开。
    _lock: SaveLock,
}

impl LocalHost {
    /// 锁住存档、开服并开始推进。存档已被占用时报错。
    pub fn open(cfg: HostConfig) -> Result<Self, String> {
        let lock = SaveLock::acquire(&cfg.dir).map_err(|e| e.to_string())?;
        // 旧布局没有整批提交，服务端也不往里存玩家，进去玩了会丢。
        if mw_migrate::needs_layout_upgrade(&cfg.dir).map_err(|e| format!("{e:?}"))? {
            return Err("world uses the old save layout; open and save it once first".into());
        }
        let meta = mw_save::read_world_meta(&cfg.dir).map_err(|e| e.to_string())?;
        let [x, y, z] = meta.spawn.ok_or("world has no spawn point")?;
        let at = |v: i64| i32::try_from(v).map_err(|_| "spawn point is out of range".to_owned());
        let (x, y, z) = (at(x)?, at(y)?, at(z)?);
        // 脚下、身体和头上的区块开服就要在，人一进来就能站住。
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y.saturating_add(dy), z).chunk());
        let mut ticket = [0; 32];
        aws_lc_rs::rand::fill(&mut ticket).map_err(|_| "no random source".to_owned())?;
        let grants = AuthorityGrants::for_owner(&ticket, &cfg.name, near.into())
            .map_err(|e| format!("{e:#}"))?;
        let cheats = load_cheats(&cfg.dir);
        grants.set_host(OWNER, cheats);
        let switch = Switch::new(grants.clone(), cfg.dir.clone(), cheats);
        let mut config = AuthorityConfig::from_saved(&cfg.dir, grants);
        config.thread_mode = Some(mw_runtime::ThreadMode::Auto);
        let service = AuthorityService::open(config).map_err(|e| format!("{e:#}"))?;
        let ticker = Ticker::start(Arc::clone(&service), cfg.dir.clone(), cfg.autosave, switch)
            .inspect_err(|_| service.close())?;
        Ok(Self {
            dir: cfg.dir,
            service,
            ticket,
            ticker: Some(ticker),
            _lock: lock,
        })
    }

    /// 存档目录。
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 世界启用的玩法包，客户端按它装配。
    pub fn requirements(&self) -> &PackRequirements {
        self.service.requirements()
    }

    /// 房主连进来用的配置，交给 [`NetSession::connect_local`]。
    pub fn owner_config(&self) -> LocalConfig {
        LocalConfig {
            service: Arc::clone(&self.service),
            ticket: self.ticket,
            expected_packs: self.requirements().clone(),
        }
    }

    /// 停住或继续。停住时世界不推进、操作不发、在场租约不走；正在做的那一拍会做完。
    pub fn set_paused(&self, session: &NetSession, paused: bool) {
        if paused {
            session.hold(true);
        }
        if let Some(ticker) = &self.ticker {
            ticker.set_paused(paused);
        }
        self.service.set_paused(paused);
        if !paused {
            session.hold(false);
        }
    }

    /// 是否停住。
    pub fn is_paused(&self) -> bool {
        self.service.is_paused()
    }

    /// 立刻存档，写到盘上才返回。暂停时也能用，个别时候会先走一两拍。
    pub fn save(&self) -> Result<(), Problem> {
        self.service
            .save_at_boundary(&self.dir)
            .map_err(|e| Problem::Save(format!("{e:#}")))
    }

    /// 取走上次之后推进和自动存档出的问题。
    pub fn take_problems(&self) -> Vec<Problem> {
        self.ticker.as_ref().map_or_else(Vec::new, Ticker::problems)
    }

    /// 按固定顺序退出，返回途中的问题。存档没写成时不做备份。
    pub fn close(mut self, session: Option<NetSession>, backup: Option<Backup>) -> Vec<Problem> {
        if let Some(session) = session {
            session.close();
        }
        self.shut(backup)
    }

    fn shut(&mut self, backup: Option<Backup>) -> Vec<Problem> {
        let Some(ticker) = self.ticker.take() else {
            return Vec::new();
        };
        let mut problems = ticker.stop();
        let saved = self.save();
        self.service.close();
        match (saved, backup) {
            (Err(e), _) => problems.push(e),
            (Ok(()), Some(b)) => {
                if let Err(e) = mw_save::backup::create_backup(&self.dir, b.stamp, b.keep) {
                    problems.push(Problem::Backup(e.to_string()));
                }
            }
            (Ok(()), None) => {}
        }
        problems
    }
}

impl Drop for LocalHost {
    fn drop(&mut self) {
        for problem in self.shut(None) {
            eprintln!("mw-local-host: {problem:?}");
        }
    }
}
