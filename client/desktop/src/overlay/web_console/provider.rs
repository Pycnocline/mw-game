//! 单机地图提供者：地表列、路标和探头图层。

use super::DIM;
use mw_console_gateway::MapProvider;
use mw_map::Column;
use mw_map_world::ColumnStore;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// 游戏线程写、网关线程读的路标与领地图层。
#[derive(Default)]
pub(super) struct Layers {
    pub(super) waypoints: Vec<(String, i32, i32)>,
    pub(super) claims: Vec<(i32, i32, i32, i32, String)>,
}

pub(super) struct Provider {
    pub(super) store: Arc<ColumnStore>,
    pub(super) layers: Arc<Mutex<Layers>>,
    #[cfg(feature = "factory")]
    pub(super) cameras: Arc<mw_console_gateway::CameraBoard>,
}

impl MapProvider for Provider {
    fn dimensions(&self) -> Vec<String> {
        vec![DIM.to_owned()]
    }
    fn column(&self, _dim: &str, x: i32, z: i32) -> Option<Column> {
        self.store.column(x, z)
    }
    fn layer(&self, _account: u64, dim: &str, kind: &str) -> Option<Value> {
        let l = self.layers.lock().ok()?;
        match kind {
            "waypoints" => Some(Value::Array(
                l.waypoints
                    .iter()
                    .map(|(name, x, z)| json!({"x": x, "z": z, "name": name}))
                    .collect(),
            )),
            "claims" if dim == DIM => Some(Value::Array(
                l.claims
                    .iter()
                    .map(|(x, z, w, h, name)| json!({"x": x, "z": z, "w": w, "h": h, "name": name}))
                    .collect(),
            )),
            "claims" => Some(json!([])),
            #[cfg(feature = "factory")]
            "cameras" => Some(Value::Array(self.cameras.markers(_account))),
            #[cfg(not(feature = "factory"))]
            "cameras" => Some(json!([])),
            _ => None,
        }
    }
}
