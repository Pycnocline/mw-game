//! A synthetic world for trying the map page without a game running.
use crate::map::MapProvider;
use mw_map::Column;
use mw_maptile::FogMap;
use serde_json::{json, Value};

/// Rolling hills with a lake, 2048 blocks wide, in one dimension.
pub struct DemoMap;

fn hash(x: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E3779B1) ^ (z as u32).wrapping_mul(0x85EBCA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^ (h >> 12)
}

fn noise(x: i32, z: i32, cell: i32) -> f32 {
    let (gx, gz) = (x.div_euclid(cell), z.div_euclid(cell));
    let (fx, fz) = (
        (x.rem_euclid(cell)) as f32 / cell as f32,
        (z.rem_euclid(cell)) as f32 / cell as f32,
    );
    let v = |a, b| (hash(a, b) & 0xFFFF) as f32 / 65535.0;
    let (sx, sz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let top = v(gx, gz) * (1.0 - sx) + v(gx + 1, gz) * sx;
    let bot = v(gx, gz + 1) * (1.0 - sx) + v(gx + 1, gz + 1) * sx;
    top * (1.0 - sz) + bot * sz
}

impl MapProvider for DemoMap {
    fn dimensions(&self) -> Vec<String> {
        vec!["overworld".into()]
    }
    fn column(&self, _dim: &str, x: i32, z: i32) -> Option<Column> {
        if x.abs() > 1024 || z.abs() > 1024 {
            return None;
        }
        let h = 56.0 + noise(x, z, 128) * 30.0 + noise(x, z, 24) * 8.0;
        let height = h as i32;
        Some(match height {
            ..=62 => Column {
                height,
                color: [218, 204, 148],
                water: (63 - height).clamp(1, 12) as u8,
            },
            63..=65 => Column {
                height,
                color: [218, 204, 148],
                water: 0,
            },
            66..=84 => Column {
                height,
                color: [96, 148, 64],
                water: 0,
            },
            85..=92 => Column {
                height,
                color: [124, 124, 128],
                water: 0,
            },
            _ => Column {
                height,
                color: [240, 244, 250],
                water: 0,
            },
        })
    }
    fn fog(&self, _account: u64, _dim: &str) -> Option<FogMap> {
        let mut f = FogMap::new();
        for cx in -40..40 {
            for cz in -40..40 {
                f.explore(cx, cz);
            }
        }
        Some(f)
    }
    fn layer(&self, _account: u64, _dim: &str, kind: &str) -> Option<Value> {
        match kind {
            "waypoints" => Some(
                json!([{"x": 0, "z": 0, "name": "出生点"}, {"x": 120, "z": -80, "name": "矿洞"}]),
            ),
            "claims" => Some(json!([{"x": -64, "z": -64, "w": 160, "h": 128, "name": "北岸工坊"}])),
            _ => None,
        }
    }
}
