//! 单机的本机网页控制台。设置环境变量 `MW_WEB_CONSOLE_PORT`（0 表示由系统选端口）后，
//! 游戏进程里开一个只监听回环地址的网关，浏览器连 `127.0.0.1` 即可看世界地图。
//!
//! 游戏线程每帧最多把少量区块列的地表写进共享的 [`ColumnStore`]，网关线程只读这份存储，
//! 不碰世界，也不会让世界生成新区块。配对码在启动时打印到标准错误，5 分钟内有效。

#[cfg(feature = "factory")]
mod cameras;
mod orders;
mod provider;

use provider::{Layers, Provider};

use super::map_source::Blocks;
use mw_console_gateway::{
    serve_until, Gateway, MapService, OrderBoard, ServeConfig, Services, ViewSource,
};
use mw_map_world::ColumnStore;
use mw_mod_waypoints::PlayerView;
use mw_play::VoxelGame;
use mw_world::ChunkPos;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DIM: &str = "overworld";
/// 单机玩家在网关里的账户编号。
const ACCOUNT: u64 = 1;
/// 每次最多发布的区块列数，避免一帧里读太多方块。
const PER_TICK: usize = 6;
const TICK_EVERY: Duration = Duration::from_millis(100);
const SAVE_EVERY: Duration = Duration::from_secs(30);
const RESCAN_EVERY: Duration = Duration::from_secs(2);

/// 单机还没有基地总览数据，先给一份空视图，网页的地图页可用。
struct EmptyOverview(Arc<orders::Orders>);
impl ViewSource for EmptyOverview {
    fn snapshot(&self, account: u64) -> Result<Vec<u8>, String> {
        if account != ACCOUNT {
            return Err("no_access".to_owned());
        }
        self.0.snapshot()
    }
    fn version(&self) -> u64 {
        1
    }
    fn overview(&self, _account: u64) -> Option<Value> {
        Some(json!({"version": 1, "now_ms": 0, "territories": []}))
    }
}

/// 本机网关的游戏线程一侧。
pub struct WebConsole {
    store: Arc<ColumnStore>,
    map: Arc<MapService>,
    layers: Arc<Mutex<Layers>>,
    todo: Vec<(i32, i32)>,
    last_tick: Instant,
    last_scan: Option<Instant>,
    stop: Arc<AtomicBool>,
    orders: Arc<orders::Orders>,
    /// 库网下单页的内容。
    board: Arc<OrderBoard>,
    #[cfg(feature = "factory")]
    cameras: cameras::Cameras,
    #[cfg(feature = "factory")]
    named: bool,
    /// 已探索地表的存档位置，单机才有。
    file: Option<PathBuf>,
    dirty: bool,
    last_save: Instant,
    /// 目前只有测试读：之后游戏内“重发配对码”命令要用。
    #[cfg_attr(not(test), allow(dead_code))]
    gateway: Arc<Gateway>,
    #[cfg_attr(not(test), allow(dead_code))]
    addr: std::net::SocketAddr,
}

impl Drop for WebConsole {
    /// 离开这一局时关掉网关，端口随之释放。
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.save();
    }
}

impl WebConsole {
    /// 读环境变量启用。没设置、端口无效或绑定失败时返回 `None`，游戏照常运行。
    pub fn from_env(world: Option<PathBuf>) -> Option<Self> {
        let port: u16 = std::env::var("MW_WEB_CONSOLE_PORT").ok()?.parse().ok()?;
        match Self::start(port, world) {
            Ok(w) => Some(w),
            Err(e) => {
                eprintln!("网页控制台未启动：{e}");
                None
            }
        }
    }

    fn start(port: u16, world: Option<PathBuf>) -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let file = world.map(|w| w.join("web_map.bin"));
        let store = Arc::new(load(file.as_deref()));
        let layers = Arc::new(Mutex::new(Layers::default()));
        #[cfg(feature = "factory")]
        let cameras = cameras::Cameras::new(ACCOUNT);
        let provider = Arc::new(Provider {
            store: store.clone(),
            layers: layers.clone(),
            #[cfg(feature = "factory")]
            cameras: cameras.board.clone(),
        });
        let map = Arc::new(MapService::new(provider, 8));
        let gateway = Arc::new(Gateway::open(None)?);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let code = gateway
            .issue_code(ACCOUNT, now)
            .map_err(|e| format!("{e:?}"))?;
        eprintln!("网页控制台 http://{addr}/  配对码 {code}（5 分钟内有效，只能用一次）");
        let gw = gateway.clone();
        let orders = Arc::new(orders::Orders::default());
        let board = Arc::new(OrderBoard::default());
        let services = Arc::new(Services {
            orders: Some(board.clone()),
            view: Arc::new(EmptyOverview(orders.clone())),
            map: Some(map.clone()),
            commands: Some(Arc::new(orders::OrderSink {
                orders: orders.clone(),
                account: ACCOUNT,
            })),
            #[cfg(feature = "factory")]
            cameras: Some(cameras.hub.clone()),
            #[cfg(not(feature = "factory"))]
            cameras: None,
        });
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("web-console".into())
            .spawn(move || {
                let _ = serve_until(listener, gw, services, ServeConfig::default(), flag);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            store,
            map,
            layers,
            todo: Vec::new(),
            last_tick: Instant::now(),
            last_scan: None,
            stop,
            orders,
            board,
            #[cfg(feature = "factory")]
            cameras,
            #[cfg(feature = "factory")]
            named: false,
            file,
            dirty: false,
            last_save: Instant::now(),
            gateway,
            addr,
        })
    }

    /// 再发一个配对码，5 分钟内有效。
    #[cfg(test)]
    fn pair_code(&self) -> Option<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        self.gateway.issue_code(ACCOUNT, now).ok()
    }

    /// 游戏线程每帧调用：执行网页排进来的请求桌订单。
    pub fn run_orders(&self, game: &mut VoxelGame) {
        self.orders.run(game);
        for account in self.board.wanted() {
            #[cfg(feature = "vault")]
            let terminals = game.order_web_views();
            #[cfg(not(feature = "vault"))]
            let terminals = Vec::new();
            self.board.publish(account, terminals);
        }
    }

    /// 刷新网页地图可见领地图层。
    #[cfg(any(test, feature = "claims"))]
    pub(super) fn set_claims(&self, claims: Vec<(i32, i32, i32, i32, String)>) {
        if let Ok(mut l) = self.layers.lock() {
            l.claims = claims;
        }
    }

    /// 每帧调用。自己限速：约每 100 毫秒发布几列，每 2 秒重新列一遍已加载区块。
    pub fn tick(&mut self, game: &VoxelGame, waypoints: &PlayerView) {
        if self.last_tick.elapsed() < TICK_EVERY {
            return;
        }
        self.last_tick = Instant::now();
        #[cfg(feature = "factory")]
        {
            if !std::mem::replace(&mut self.named, true) {
                self.cameras.name_blocks(game);
            }
            self.cameras.publish(game);
        }
        if self.last_scan.is_none_or(|t| t.elapsed() >= RESCAN_EVERY) && self.todo.is_empty() {
            self.last_scan = Some(Instant::now());
            let cols: BTreeSet<(i32, i32)> = game
                .loaded_chunks()
                .into_iter()
                .map(|ChunkPos { x, z, .. }| (x, z))
                .collect();
            self.todo = cols.into_iter().collect();
            if let Ok(mut l) = self.layers.lock() {
                l.waypoints = waypoints
                    .list()
                    .iter()
                    .map(|w| (w.name.clone(), w.pos[0], w.pos[2]))
                    .collect();
            }
        }
        let near_y = game.player().body.pos.y.floor() as i32;
        let blocks = Blocks(game);
        for _ in 0..PER_TICK {
            let Some((cx, cz)) = self.todo.pop() else {
                break;
            };
            if self.store.publish(&blocks, cx, cz, near_y) {
                self.map.invalidate_chunk(DIM, cx, cz);
                self.dirty = true;
            }
        }
        if self.dirty && self.last_save.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }
}

impl WebConsole {
    /// 已探索地表写进存档目录的 `web_map.bin`：先写临时文件再换名。写失败只打日志，不影响游戏。
    fn save(&mut self) {
        self.last_save = Instant::now();
        let Some(file) = &self.file else { return };
        if !self.dirty {
            return;
        }
        let tmp = file.with_extension("bin.tmp");
        match std::fs::write(&tmp, self.store.encode()).and_then(|_| std::fs::rename(&tmp, file)) {
            Ok(()) => self.dirty = false,
            Err(e) => eprintln!("网页地图存档失败：{e}"),
        }
    }
}

/// 读已探索地表。没有文件是正常的；文件损坏时从空白开始，旧文件在下次存档时被换掉。
fn load(file: Option<&std::path::Path>) -> ColumnStore {
    let Some(bytes) = file.and_then(|f| std::fs::read(f).ok()) else {
        return ColumnStore::new();
    };
    ColumnStore::decode(&bytes).unwrap_or_else(|_| {
        eprintln!("网页地图存档无法读取，从空白开始");
        ColumnStore::new()
    })
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "factory"))]
mod tests_orders;

#[cfg(all(test, feature = "factory"))]
mod tests_snapshot;

#[cfg(all(test, feature = "vault"))]
mod tests_vault;

#[cfg(all(test, feature = "factory"))]
mod tests_cameras;
