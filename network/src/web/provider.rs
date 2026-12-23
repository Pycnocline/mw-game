//! 网关读世界的两个入口：地图提供者和总览视图。它们只读共享存储，不碰权威世界。

use super::claims::ClaimStore;
use super::fog::FogStore;
use super::marks::MarkStore;
use super::snapshot::Snapshots;
use mw_console_gateway::{CameraBoard, MapProvider, ViewSource};
use mw_map::Column;
use mw_map_world::ColumnStore;
use mw_maptile::FogMap;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// 网页地图里主世界的名字。
pub const DIM: &str = "overworld";

/// 权威线程写、网关线程读的地图数据。
pub struct ServerMap {
    /// 已发布的地表列。
    pub columns: Arc<ColumnStore>,
    /// 各队伍到过的区块。
    pub fog: Arc<FogStore>,
    /// 各账户的路标。
    pub marks: Arc<MarkStore>,
    /// 领地图层只读副本（本队与公开领地）。
    pub claims: Arc<ClaimStore>,
    /// 监控探头清单，地图的探头图层用。
    pub cameras: Arc<CameraBoard>,
    /// 数据变化计数，总览视图据此推送。
    pub version: Arc<AtomicU64>,
}

impl MapProvider for ServerMap {
    fn dimensions(&self) -> Vec<String> {
        vec![DIM.to_owned()]
    }
    fn column(&self, dim: &str, x: i32, z: i32) -> Option<Column> {
        (dim == DIM).then(|| self.columns.column(x, z)).flatten()
    }
    /// 队伍编号等于账户编号：每个玩家自成一队，直到服务端有真正的队伍表。
    fn fog(&self, account: u64, dim: &str) -> Option<FogMap> {
        Some(if dim == DIM {
            self.fog.team(account)
        } else {
            FogMap::new()
        })
    }
    fn layer(&self, account: u64, dim: &str, kind: &str) -> Option<Value> {
        match kind {
            "waypoints" if dim == DIM => Some(Value::Array(
                self.marks
                    .of(account)
                    .into_iter()
                    .map(|(name, x, z)| json!({"x": x, "z": z, "name": name}))
                    .collect(),
            )),
            "claims" if dim == DIM => Some(Value::Array(
                self.claims
                    .of(account)
                    .into_iter()
                    .map(|c| json!({"x": c.x, "z": c.z, "w": c.w, "h": c.h, "name": c.name}))
                    .collect(),
            )),
            "cameras" if dim == DIM => Some(Value::Array(self.cameras.markers(account))),
            "waypoints" | "claims" | "cameras" => Some(json!([])),
            _ => None,
        }
    }
}

/// 总览视图：版本号随地图数据变化，领地列表等服务端有数据源后再填。
pub struct Overview {
    /// 与 [`ServerMap::version`] 共用的计数。
    pub version: Arc<AtomicU64>,
    /// 离线预演快照的请求队列。
    pub snapshots: Arc<Snapshots>,
}

impl ViewSource for Overview {
    fn snapshot(&self, account: u64) -> Result<Vec<u8>, String> {
        self.snapshots.request(account)
    }

    fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }
    fn overview(&self, _account: u64) -> Option<Value> {
        Some(json!({"version": self.version(), "now_ms": 0, "territories": []}))
    }
}
