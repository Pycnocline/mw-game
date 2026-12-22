//! 工作线程的主循环：收主线程的消息，按各自的间隔轮流同步。
use super::*;

pub(crate) struct Channels {
    pub(crate) req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    pub(crate) cmd_rx: tokio_mpsc::UnboundedReceiver<WorkerMsg>,
    pub(crate) event_tx: mpsc::Sender<SessionEvent>,
    pub(crate) vehicle_rx: tokio::sync::watch::Receiver<Option<crate::VehicleAsk>>,
    pub(crate) motion_rx: tokio::sync::watch::Receiver<Vec<[i32; 3]>>,
    pub(crate) pose_rx: tokio::sync::watch::Receiver<(u64, Option<crate::PlayerPose>)>,
    /// 会话建好后由后台线程放进来。
    pub(crate) traffic: Arc<std::sync::OnceLock<Arc<crate::Traffic>>>,
}

pub(crate) fn run(
    cfg: RemoteConfig,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    channels: Channels,
) {
    let Channels {
        mut req_rx,
        mut cmd_rx,
        event_tx,
        pose_rx,
        vehicle_rx,
        motion_rx,
        traffic,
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
        let mut w = Worker::new(cfg, blocks, source, event_tx);
        let _ = traffic.set(w.client.session().traffic());
        w.presence.pose = Some(pose_rx);
        let _vehicles = w.watch_vehicles(vehicle_rx);
        let _motions = w.watch_motions(motion_rx);
        w.emit(SessionEvent::StateChanged(SessionState::Connecting));
        loop {
            while let Ok(msg) = cmd_rx.try_recv() {
                if !w.handle_msg(msg) {
                    w.leave_presence().await;
                    return;
                }
            }
            w.sync_chunk_center();
            let now = Instant::now();
            while let Ok(pos) = req_rx.try_recv() {
                w.enqueue_chunk_request(pos, now);
            }
            let mut fetched_pending = false;
            if !w.connected {
                if let Some(at) = w.next_retry_at {
                    if Instant::now() >= at {
                        w.try_connect().await;
                    }
                }
            } else {
                w.poll_presence().await;
                w.flush_queued_cmds().await;
                if w.connected {
                    w.flush_srv_cmds().await;
                }
                if w.connected {
                    w.flush_chat().await;
                }
                w.flush_window_queries().await;
                if w.connected {
                    w.fetch_urgent().await;
                    fetched_pending = w.sync_chunks().await;
                }
                if w.chat_poll_due() {
                    w.poll_chat().await;
                }
                if w.connected && w.last_roster_at.elapsed() >= ROSTER_INTERVAL {
                    w.poll_roster().await;
                }
                if w.connected && w.last_inv_at.elapsed() >= INV_INTERVAL {
                    w.poll_inventory().await;
                }
                if w.connected && w.last_death_at.elapsed() >= INV_INTERVAL {
                    w.poll_death().await;
                }
            }
            let pause = if w.connected && fetched_pending && w.has_ready_pending(Instant::now()) {
                Duration::from_millis(2)
            } else {
                LOOP_TICK
            };
            tokio::time::sleep(pause).await;
        }
    });
}
