//! 网关线程与权威线程共享的数据：地图列、迷雾、设备令牌和监听地址。

use super::claims::ClaimView;
use super::commands::{WebOps, WebSink};
use super::fog::FogStore;
use super::marks::Mark;
use super::provider::{Overview, ServerMap, DIM};
use super::receipt::WebReceipt;
use super::snapshot::Snapshots;
use mw_console_gateway::{
    serve_until, CameraBoard, CameraHub, Gateway, MapService, OrderBoard, ServeConfig, Services,
};
use mw_map_world::{BlockSource, ColumnStore};
use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SAVE_EVERY: Duration = Duration::from_secs(30);
/// 网页地图每秒最多重建的瓦片数。
const TILES_PER_SECOND: u32 = 8;

/// 启动网页控制台所需的设置。默认关闭：不构造它就不开任何端口。
#[derive(Clone, Debug)]
pub struct WebSetup {
    /// 监听地址。端口为 0 时由系统选。
    pub bind: SocketAddr,
    /// 数据目录，一般是存档目录下的 `web/`。
    pub dir: PathBuf,
}

impl WebSetup {
    /// 只绑回环地址是默认；绑到其他地址必须显式 `expose`，并应放在带 TLS 的反向代理后面
    /// （网关自己只讲明文 HTTP，见 `docs/design/web/security.md`）。
    pub fn new(bind: SocketAddr, expose: bool, save_dir: &Path) -> Result<Self, String> {
        if !bind.ip().is_loopback() && !expose {
            return Err(format!(
                "网页控制台地址 {bind} 不是回环地址；对外开放须同时指定 --web-console-expose，并放在 TLS 反向代理之后"
            ));
        }
        Ok(Self {
            bind,
            dir: save_dir.join("web"),
        })
    }
}

/// 网页控制台的共享状态，同时是网关线程的所有者：全部引用释放后网关线程停止。
pub struct Shared {
    map: Arc<ServerMap>,
    service: Arc<MapService>,
    cameras: Arc<CameraBoard>,
    hub: Arc<CameraHub>,
    gateway: Arc<Gateway>,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    dir: PathBuf,
    ops: Arc<WebOps>,
    snapshots: Arc<Snapshots>,
    orders: Arc<OrderBoard>,
    state: Mutex<Saved>,
}

struct Saved {
    columns_dirty: bool,
    fog_dirty: bool,
    last: Instant,
}

impl Shared {
    /// 读存档、绑定监听并启动网关线程。读不出的旧文件从空白开始并打日志。
    pub fn open(setup: &WebSetup) -> Result<Arc<Self>, String> {
        std::fs::create_dir_all(&setup.dir).map_err(|e| e.to_string())?;
        let columns = read(&setup.dir.join("columns.bin"), ColumnStore::decode).unwrap_or_default();
        let fog = read(&setup.dir.join("fog.bin"), |b| {
            FogStore::decode(b).ok_or(())
        })
        .unwrap_or_default();
        let version = Arc::new(AtomicU64::new(1));
        let cameras = Arc::new(CameraBoard::default());
        let map = Arc::new(ServerMap {
            columns: Arc::new(columns),
            fog: Arc::new(fog),
            marks: Arc::default(),
            claims: Arc::default(),
            cameras: cameras.clone(),
            version: version.clone(),
        });
        let service = Arc::new(MapService::new(map.clone(), TILES_PER_SECOND));
        let gateway = Arc::new(Gateway::open(Some(setup.dir.join("gateway")))?);
        let listener = TcpListener::bind(setup.bind).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let ops = Arc::new(WebOps::default());
        let hub = Arc::new(CameraHub::new(cameras.clone()));
        let snapshots = Arc::new(Snapshots::default());
        let orders = Arc::new(OrderBoard::default());
        let services = Arc::new(Services {
            view: Arc::new(Overview {
                version,
                snapshots: snapshots.clone(),
            }),
            map: Some(service.clone()),
            commands: Some(Arc::new(WebSink { ops: ops.clone() })),
            cameras: Some(hub.clone()),
            orders: Some(orders.clone()),
        });
        let (gw, flag) = (gateway.clone(), stop.clone());
        std::thread::Builder::new()
            .name("web-console".into())
            .spawn(move || {
                let _ = serve_until(listener, gw, services, ServeConfig::default(), flag);
            })
            .map_err(|e| e.to_string())?;
        Ok(Arc::new(Self {
            map,
            service,
            cameras,
            hub,
            gateway,
            addr,
            stop,
            dir: setup.dir.clone(),
            ops,
            snapshots,
            orders,
            state: Mutex::new(Saved {
                columns_dirty: false,
                fog_dirty: false,
                last: Instant::now(),
            }),
        }))
    }

    pub(super) fn cameras(&self) -> &CameraBoard {
        &self.cameras
    }

    pub(super) fn camera_hub(&self) -> &CameraHub {
        &self.hub
    }

    #[cfg(test)]
    pub(super) fn map(&self) -> &ServerMap {
        &self.map
    }

    /// 把日志里恢复出的回执交还网关，然后开始接指令。
    pub(crate) fn resume(&self, done: &[(u64, WebReceipt)]) {
        let now = wall_ms();
        for (account, r) in done {
            let who = (*account, r.device);
            if !self
                .gateway
                .restore_command(who, r.op, r.hash, &r.result, now)
            {
                eprintln!("网页控制台无法保存指令回执");
            }
        }
        self.ops.open();
    }

    /// 换上一份新的路标副本。
    pub(super) fn set_marks(&self, marks: BTreeMap<u64, Vec<Mark>>) {
        self.map.marks.set(marks);
    }

    /// 换上一份新的领地副本。
    pub(super) fn set_claims(&self, view: ClaimView) {
        self.map.claims.set(view);
    }

    /// 画面里方块编号对应的名称（存档方块表）。
    pub(crate) fn set_block_names(&self, names: Vec<String>) {
        self.cameras.set_block_names(names);
    }

    /// 设置谁能看监控画面；设置前谁都看不到。
    pub(crate) fn set_camera_viewers(&self, viewers: impl Fn(u64) -> bool + Send + 'static) {
        self.cameras.set_allowed(viewers);
    }

    /// 网页指令队列，权威线程每刻取走。
    pub fn ops(&self) -> &Arc<WebOps> {
        &self.ops
    }

    /// 离线预演快照队列，权威线程每刻取走。
    pub fn snapshots(&self) -> &Arc<Snapshots> {
        &self.snapshots
    }

    /// 下单页的内容，权威线程按需填。
    pub(crate) fn orders(&self) -> &OrderBoard {
        &self.orders
    }

    /// 网关实际监听的地址。
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// 给玩家（账户编号等于玩家编号）发一个配对码，5 分钟内有效，只能用一次。
    pub fn issue_code(&self, player: u64) -> Result<String, String> {
        self.gateway
            .issue_code(player, wall_ms())
            .map_err(|e| format!("{e:?}"))
    }

    /// 发布一列区块的地表；有变化时让对应地图瓦片失效。
    pub(super) fn publish<B: BlockSource + ?Sized>(&self, src: &B, cx: i32, cz: i32, near_y: i32) {
        if self.map.columns.publish(src, cx, cz, near_y) {
            self.service.invalidate_chunk(DIM, cx, cz);
            self.touch(true, false);
        }
    }

    /// 记下队伍到过的区块；新到过的区块让瓦片刷新，网页上迷雾随之散开。
    pub(super) fn explore(&self, team: u64, cx: i32, cz: i32) {
        if self.map.fog.explore(team, cx, cz) {
            self.service.invalidate_chunk(DIM, cx, cz);
            self.touch(false, true);
        }
    }

    fn touch(&self, columns: bool, fog: bool) {
        self.map.version.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut s) = self.state.lock() {
            s.columns_dirty |= columns;
            s.fog_dirty |= fog;
        }
    }

    /// 距上次存盘够久且有改动时存盘。
    pub(super) fn save_if_due(&self) {
        let due = self
            .state
            .lock()
            .is_ok_and(|s| s.last.elapsed() >= SAVE_EVERY);
        if due {
            self.save();
        }
    }

    /// 先写临时文件再换名；写失败只打日志，下次再试。
    pub fn save(&self) {
        let Ok(mut s) = self.state.lock() else { return };
        s.last = Instant::now();
        if s.columns_dirty && write(&self.dir.join("columns.bin"), &self.map.columns.encode()) {
            s.columns_dirty = false;
        }
        if s.fog_dirty && write(&self.dir.join("fog.bin"), &self.map.fog.encode()) {
            s.fog_dirty = false;
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn read<T, E>(file: &Path, parse: impl FnOnce(&[u8]) -> Result<T, E>) -> Option<T> {
    let bytes = std::fs::read(file).ok()?;
    match parse(&bytes) {
        Ok(v) => Some(v),
        Err(_) => {
            eprintln!("网页控制台存档 {} 无法读取，从空白开始", file.display());
            None
        }
    }
}

fn write(file: &Path, bytes: &[u8]) -> bool {
    let tmp = file.with_extension("tmp");
    match std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, file)) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("网页控制台存档失败 {}：{e}", file.display());
            false
        }
    }
}
