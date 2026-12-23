//! 启动后台会话线程：对面可以是远端服务端，也可以是本进程里的权威服务。
use super::*;

impl NetSession {
    /// 创建远程区块源并启动后台联机线程，立即开始加密握手。
    pub fn connect(cfg: RemoteConfig, blocks: Arc<dyn BlockRegistry + Send + Sync>) -> Self {
        let (source, req_rx) = RemoteChunkSource::pair();
        Self::connect_with_source(cfg, blocks, source, req_rx)
    }

    /// 使用外部预创建的 [`RemoteChunkSource`] 启动后台联机线程（便于先构造 `VoxelGame::open_remote`）。
    pub fn connect_with_source(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    ) -> Self {
        Self::start(cfg.open(), blocks, source, req_rx)
    }

    /// 连本进程里的权威服务，其余与 [`Self::connect_with_source`] 完全一样。
    pub fn connect_local(
        cfg: LocalConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    ) -> Self {
        Self::start(cfg.open(), blocks, source, req_rx)
    }

    fn start(
        opened: config::Opened,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::channel();
        let src = Arc::clone(&source);
        let (pose, pose_rx) = tokio::sync::watch::channel((0, None));
        let (walk, trail_rx) = session_move::Walk::new();
        let (vehicles, vehicle_rx) = tokio::sync::watch::channel(None);
        let (helm, helm_rx) = tokio::sync::watch::channel(None);
        let (motions, motion_rx) = tokio::sync::watch::channel(Vec::new());
        let traffic = Arc::<OnceLock<_>>::default();
        let shared = Arc::clone(&traffic);
        let sim_cap = Arc::new(AtomicU8::new(0));
        let worker_sim_cap = Arc::clone(&sim_cap);
        let worker = std::thread::Builder::new()
            .name("mw-net".into())
            .spawn(move || {
                worker::run(
                    opened,
                    blocks,
                    src,
                    worker::Channels {
                        req_rx,
                        cmd_rx,
                        event_tx,
                        pose_rx,
                        trail_rx,
                        vehicle_rx,
                        helm_rx,
                        motion_rx,
                        traffic: shared,
                        sim_cap: worker_sim_cap,
                    },
                )
            })
            .ok();
        Self {
            source,
            pose,
            walk,
            vehicles,
            helm,
            motions,
            spawn_serial: AtomicU64::new(0),
            chunk_update_seq: AtomicU64::new(0),
            cmd_tx,
            event_rx: Mutex::new(event_rx),
            actors: actors::ActorFeed::default(),
            worker,
            prediction: AtomicU64::new(0),
            traffic,
            sim_cap,
        }
    }
}
