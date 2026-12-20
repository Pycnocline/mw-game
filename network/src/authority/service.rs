//! 实时权威服务：在独立模拟线程中托管 `World`，通过通道与异步网络线程交互。

pub(super) mod terrain;
use super::grants::AuthorityGrants;
use super::handshake::{HandshakeReply, MAX_APPEARANCE_LEN, MAX_HANDSHAKE_LEN};
use super::packs::PackInfo;
use super::queue::{Queue, REQUEST_CAPACITY};
use super::roster::RosterSnapshot;
use super::state::{build_state, handle_request, SimRequest};
use crate::dimension::DimGate;
use crate::save_read::PublishOptions;
use crate::sync::{Publication, SyncService};
use anyhow::{ensure, Context, Result};
use mw_runtime::{MissingPackPolicy, PackManifest, PackRequirements, ThreadBudget, ThreadMode};
use mw_world::ChunkPos;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

/// 实时权威服务的启动配置。
#[derive(Clone, Debug)]
pub struct AuthorityConfig {
    /// 世界存档目录路径。
    pub save_dir: PathBuf,
    /// 玩家票据与区块权限表。
    pub grants: AuthorityGrants,
    /// 初始发布场景修订号，须大于 `0`。
    pub initial_revision: u64,
    /// `World` 固定步长，单位毫秒。
    pub tick_ms: u32,
    /// 一致快照读盘选项（含停用模块列表）。
    pub publish: PublishOptions,
    /// 可选线程预算模式；为 `None` 时保持单线程（适合确定性测试）。
    pub thread_mode: Option<ThreadMode>,
    /// 回执字节预算，命令服务与场景同步服务共用。
    pub receipts: mw_session::LedgerConfig,
    /// 按玩家（`PlayerId`）跨传输共享的聊天与命令限流配置。
    pub rate_limits: mw_session::RateConfig,
    /// 显式模式下为本服启用的内容，自动模式下为可供恢复的已安装清单。
    pub packs: Vec<PackManifest>,
    /// 是否按存档的当前选择从已安装清单中装配。
    pub restore_packs: bool,
    /// 存档记录的玩法包在开服装配中缺失时的处理策略。
    pub missing_pack_policy: MissingPackPolicy,
    /// 分区生物的历史与固定版本暂存预算。
    pub wildlife: super::WildlifeLimits,
    /// 玩家背包使用的物品表。为 `None` 时用基础沙盒的内置物品。
    pub items: Option<Arc<mw_items::ItemRegistry>>,
}

impl AuthorityConfig {
    /// 恢复世界当前启用的玩法包。缺少必需包时默认拒开，已明确休眠的包仍保留。
    pub fn from_saved(save_dir: impl Into<PathBuf>, grants: AuthorityGrants) -> Self {
        Self {
            packs: mw_pack_host::BUILTINS.to_vec(),
            restore_packs: true,
            missing_pack_policy: MissingPackPolicy::Refuse,
            ..Self::new(save_dir, grants)
        }
    }

    /// 以存档目录与授权表构造默认配置（`tick_ms = 50`，修订号 `1`，纯底座空包清单）。
    pub fn new(save_dir: impl Into<PathBuf>, grants: AuthorityGrants) -> Self {
        Self {
            save_dir: save_dir.into(),
            grants,
            initial_revision: 1,
            tick_ms: 50,
            publish: PublishOptions::default(),
            thread_mode: None,
            receipts: mw_session::LedgerConfig::default(),
            rate_limits: mw_session::RateConfig::default(),
            packs: Vec::new(),
            restore_packs: false,
            missing_pack_policy: MissingPackPolicy::KeepDormant,
            wildlife: Default::default(),
            items: None,
        }
    }
}

/// 运行实时 `mw_runtime::World` 并接收幂等命令的权威服务端句柄（可安全跨线程共享）。
pub struct AuthorityService {
    pub(super) queue: Arc<Queue>,
    pub(super) instance: [u8; 16],
    pub(super) grants: AuthorityGrants,
    pub(super) dims: Arc<DimGate>,
    loads: Option<terrain::Loads>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    budget: ThreadBudget,
    ledger: Arc<mw_session::ReceiptLedger>,
    pub(super) rate_limiter: Mutex<mw_session::PlayerRateLimiter>,
    pub(super) started: Instant,
    packs: PackInfo,
}

impl Drop for AuthorityService {
    fn drop(&mut self) {
        self.queue.close();
    }
}

impl AuthorityService {
    /// 从一致快照存档启动独占模拟线程并构建初始场景发布缓存。
    pub fn open(cfg: AuthorityConfig) -> Result<Arc<Self>> {
        ensure!(cfg.initial_revision > 0, "invalid initial revision");
        let mut instance = [0; 16];
        aws_lc_rs::rand::fill(&mut instance)
            .map_err(|_| anyhow::anyhow!("startup id unavailable"))?;
        let positions = cfg.grants.positions();
        ensure!(!positions.is_empty(), "access list is empty");
        let grants = cfg.grants.clone();
        let dir = cfg.save_dir.clone();
        let rate_limits = cfg.rate_limits;
        let ledger = mw_session::ReceiptLedger::new(cfg.receipts);
        let thread_ledger = Arc::clone(&ledger);
        let dims = Arc::new(DimGate::default());
        let thread_dims = Arc::clone(&dims);
        let publications = Arc::new(RwLock::new(BTreeMap::new()));
        let pubs_for_thread = Arc::clone(&publications);
        let queue = Arc::new(Queue::new(REQUEST_CAPACITY));
        let worker_queue = Arc::clone(&queue);
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(ThreadBudget, PackInfo)>>();
        std::thread::Builder::new()
            .name("mw-authority".into())
            .spawn(move || {
                let mut st = match build_state(
                    cfg,
                    positions,
                    pubs_for_thread,
                    thread_ledger,
                    thread_dims,
                ) {
                    Ok((st, budget, packs)) => {
                        let _ = ready_tx.send(Ok((budget, packs)));
                        st
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                while let Some(req) = worker_queue.next() {
                    handle_request(&mut st, req);
                }
            })?;
        let (budget, packs) = ready_rx.recv().context("authority thread stopped")??;
        let loads = if grants.regional() {
            Some(terrain::Loads::new(dir, budget)?)
        } else {
            None
        };
        Ok(Arc::new(Self {
            loads,
            queue,
            instance,
            grants,
            dims,
            publications,
            budget,
            ledger,
            rate_limiter: Mutex::new(mw_session::PlayerRateLimiter::new(rate_limits)),
            started: Instant::now(),
            packs,
        }))
    }

    fn control(&self, request: SimRequest) -> Result<()> {
        ensure!(self.queue.control(request), "authority stopped");
        Ok(())
    }

    /// 维度门禁：存档声明的维度、各玩家当前维度与 `dim_epoch`。
    ///
    /// 玩法接线在玩家换维度时调用 [`DimGate::switch`]，在额外维度拥有模拟实例后调用
    /// [`DimGate::mount`]。未挂载的维度会拒绝全部读写，请求不会落到主维度上。
    pub fn dimensions(&self) -> &Arc<DimGate> {
        &self.dims
    }

    /// 本次权威服务实际生效的线程预算。
    pub fn thread_budget(&self) -> ThreadBudget {
        self.budget
    }

    /// 从当前生效装配计划导出的权威必需玩法包清单与摘要。
    pub fn requirements(&self) -> &PackRequirements {
        &self.packs.requirements
    }

    /// 升序列出只保留版本和数据、没有装配到本服的玩法包。
    pub fn dormant_packs(&self) -> &[String] {
        &self.packs.dormant
    }

    /// 推进一次权威 `World` 固定步，并在快照修订变化时刷新增量发布缓存。
    pub fn tick(&self) -> Result<()> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Tick(reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 启动按固定间隔驱动 [`Self::tick`] 的后台推进任务。
    ///
    /// 推进在阻塞线程池里等待模拟线程，不占用异步工作线程；落后时延后下一次而不是补帧。
    pub fn spawn_ticker(self: &Arc<Self>, interval: Duration) -> tokio::task::JoinHandle<()> {
        let service = Arc::clone(self);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(interval);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                ticker.tick().await;
                let worker = Arc::clone(&service);
                match tokio::task::spawn_blocking(move || worker.tick()).await {
                    Ok(Ok(())) => {}
                    _ => break,
                }
            }
        })
    }

    /// 在安全边界将脏区块写入区域文件并调用 `World::save_at_boundary` 持久化系统域与回执账本。
    pub fn save_at_boundary(&self, dir: &Path) -> Result<()> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Save(dir.to_path_buf(), reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 读取权威地形当前累计的放置次数。
    pub fn placements(&self) -> Result<u64> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Placements(reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 读取当前活跃玩家列表与最新已发布的场景修订号。
    pub fn roster(&self) -> Result<RosterSnapshot> {
        let (reply, rx) = mpsc::channel();
        self.control(SimRequest::Roster(reply))?;
        rx.recv().context("authority stopped")?
    }

    /// 构造共享同一授权表与实时发布缓存的只读场景同步服务。
    pub fn sync_service(self: &Arc<Self>) -> SyncService {
        let grants = self.grants.clone();
        let subscriptions = self.grants.clone();
        let pubs = Arc::clone(&self.publications);
        SyncService::with_ledger(
            move |ticket, pos| grants.authorize(ticket, pos),
            move |_, pos| pubs.read().ok()?.get(&pos).map(|p| (**p).clone()),
            Arc::clone(&self.ledger),
        )
        .with_gate(Arc::clone(&self.dims))
        .with_subscription(move |player, pos| subscriptions.subscription(player, pos))
    }

    /// 核对进服前的必需玩法包清单；纯外观资源包差异不阻断进入，且绝不在此登记在线玩家。
    pub(crate) async fn respond_requirements(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.grants
            .authorize_any(&ticket)
            .context("requirements access denied")?;
        let req_len = reader.read_u32_le().await? as usize;
        ensure!(
            (1..=MAX_HANDSHAKE_LEN).contains(&req_len),
            "invalid handshake requirements length"
        );
        let mut req_bytes = vec![0u8; req_len];
        reader.read_exact(&mut req_bytes).await?;
        let app_len = reader.read_u16_le().await? as usize;
        ensure!(
            app_len <= MAX_APPEARANCE_LEN,
            "appearance pack identifier too long"
        );
        let mut app_bytes = vec![0u8; app_len];
        reader.read_exact(&mut app_bytes).await?;
        let _appearance =
            std::str::from_utf8(&app_bytes).context("invalid appearance pack utf8")?;
        let local = PackRequirements::from_bytes(&req_bytes).map_err(|e| anyhow::anyhow!(e))?;
        let reply = match self.requirements().verify_client(&local) {
            Ok(()) => HandshakeReply::Accepted {
                server: self.requirements().clone(),
            },
            Err(mismatch) => HandshakeReply::Rejected {
                mismatch,
                server: self.requirements().clone(),
            },
        };
        reply.encode()
    }
}
