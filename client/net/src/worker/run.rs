//! 工作线程的主循环：收主线程的消息，按各自的间隔轮流同步。
use super::*;

pub(crate) struct Channels {
    pub(crate) req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    pub(crate) cmd_rx: tokio_mpsc::UnboundedReceiver<WorkerMsg>,
    pub(crate) event_tx: mpsc::Sender<SessionEvent>,
    pub(crate) vehicle_rx: tokio::sync::watch::Receiver<Option<crate::VehicleAsk>>,
    pub(crate) helm_rx: tokio::sync::watch::Receiver<Option<crate::HelmAsk>>,
    pub(crate) motion_rx: tokio::sync::watch::Receiver<Vec<[i32; 3]>>,
    pub(crate) pose_rx: tokio::sync::watch::Receiver<(u64, Option<crate::PlayerPose>)>,
    pub(crate) trail_rx: tokio::sync::watch::Receiver<crate::trail::Unconfirmed>,
    /// 会话建好后由后台线程放进来。
    pub(crate) traffic: Arc<std::sync::OnceLock<Arc<crate::Traffic>>>,
    /// 握手收到的服务端模拟距离上限（0 表示尚未收到）。
    pub(crate) sim_cap: Arc<std::sync::atomic::AtomicU8>,
}

pub(crate) fn run(
    opened: crate::config::Opened,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    channels: Channels,
) {
    let Channels {
        req_rx,
        mut cmd_rx,
        event_tx,
        pose_rx,
        trail_rx,
        vehicle_rx,
        helm_rx,
        motion_rx,
        traffic,
        sim_cap,
    } = channels;
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        let _ = event_tx.send(SessionEvent::StateChanged(SessionState::Disconnected {
            reason: "failed to create async runtime".to_owned(),
        }));
        return;
    };
    rt.block_on(async move {
        let mut w = Worker::over(opened, blocks, source, event_tx);
        w.sim_cap = sim_cap;
        let _ = traffic.set(w.client.session().traffic());
        w.presence.pose = Some(pose_rx.clone());
        w.start_mover(trail_rx);
        w.fetcher = Some(fetcher::Fetcher::spawn(fetcher::Inputs {
            client: w.client.clone(),
            mode: w.cfg.mode,
            blocks: w.blocks.clone(),
            ops: w.scene_op.clone(),
            wanted: req_rx,
            pose: pose_rx,
        }));
        let _vehicles = w.watch_vehicles(vehicle_rx);
        let _helm = w.send_helm(helm_rx);
        let _motions = w.watch_motions(motion_rx);
        w.emit(SessionEvent::StateChanged(SessionState::Connecting));
        let (mut first, mut closed) = (None, false);
        loop {
            while let Some(msg) = first.take().or_else(|| cmd_rx.try_recv().ok()) {
                if matches!(msg, WorkerMsg::Hold(true) | WorkerMsg::Finish) {
                    w.flush_ops().await;
                }
                if !w.handle_msg(msg) {
                    w.leave_presence().await;
                    return;
                }
            }
            if !w.connected {
                if let Some(at) = w.next_retry_at {
                    if Instant::now() >= at {
                        w.try_connect().await;
                    }
                }
            } else {
                // 挖放先走，免得每次都等一个位置上报的往返。还没报过位置时先报，服务端
                // 靠它决定视距中心。
                if !w.presence.joined() {
                    w.poll_presence().await;
                }
                if w.connected && !w.held {
                    w.flush_queued_cmds().await;
                }
                if w.connected {
                    w.poll_presence().await;
                }
                if w.connected && !w.held {
                    w.flush_srv_cmds().await;
                }
                if w.connected && !w.held {
                    w.flush_chat().await;
                }
                w.flush_window_queries().await;
                if w.connected {
                    w.fetch_urgent().await;
                    w.sync_chunks().await;
                }
            }
            // 有命令或有查询回来就马上再走一圈；别的活按固定间隔看一眼。
            tokio::select! {
                msg = cmd_rx.recv(), if !closed => match msg {
                    Some(msg) => first = Some(msg),
                    None => closed = true,
                },
                arrival = w.next_landed() => {
                    match arrival {
                        polls::Arrival::Poll(done) => w.land(done).await,
                        polls::Arrival::Chunk(done) => w.install_one(done).await,
                    }
                    w.finish_polls().await;
                }
                _ = tokio::time::sleep(LOOP_TICK) => {}
            }
        }
    });
}
